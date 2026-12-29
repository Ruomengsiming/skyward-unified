//! Signal levels the status bar draws, read the way AERA's SignalSample
//! reads them: NAS GetSignalInfo TLVs, one per RAT.
//!
//! Pure so it can be unit-tested on the host; `cellular` only wires the QMI
//! round-trip and the snapshot.

/// A signal level the modem measured: the technology it was measured on, the
/// level in dBm, and the four steps the status bar draws.
pub type Measured = (&'static str, i32, u32);

/// The signal a GetSignalInfo body carries: the RAT that produced a level in
/// range, that level in dBm, and the four steps the stock bar draws for it.
///
/// Each RAT has its own TLV and its own shape — NR RSRP is the i16 at the
/// start of `0x17` (with `0x8000` as the inactive sentinel), LTE RSRP the i16
/// at offset 2 of `0x14`, WCDMA and GSM an i8 at the start of `0x13` and
/// `0x12`. A value outside −160..−20 dBm is not a measurement, so that RAT
/// falls through to the next. The RAT that produced the level also names the
/// technology the status bar writes above the bars.
pub fn signal_of(body: &[u8]) -> Option<Measured> {
    let tlv = |tag: u8| tlv_value(body, tag);
    let measured = |value: i32| (-160..=-20).contains(&value);
    let nr = tlv(0x17).and_then(|v| (v.len() >= 2).then(|| i16::from_le_bytes([v[0], v[1]]) as i32));
    let lte = tlv(0x14).and_then(|v| (v.len() >= 4).then(|| i16::from_le_bytes([v[2], v[3]]) as i32));
    let wcdma = tlv(0x13).and_then(|v| (!v.is_empty()).then(|| i32::from(v[0] as i8)));
    let gsm = tlv(0x12).and_then(|v| (!v.is_empty()).then(|| i32::from(v[0] as i8)));
    let (rat, dbm) = match [nr, lte, wcdma, gsm] {
        [Some(v), _, _, _] if measured(v) => ("5G", v),
        [_, Some(v), _, _] if measured(v) => ("4G", v),
        [_, _, Some(v), _] if measured(v) => ("3G", v),
        [_, _, _, Some(v)] if measured(v) => ("2G", v),
        _ => return None,
    };
    Some((rat, dbm, bars_of_rsrp(rat, dbm)))
}

/// One TLV of a QMI body: type, little-endian length, value.
fn tlv_value(body: &[u8], tag: u8) -> Option<Vec<u8>> {
    let mut i = 0usize;
    while i + 3 <= body.len() {
        let t = body[i];
        let len = u16::from_le_bytes([body[i + 1], body[i + 2]]) as usize;
        let start = i + 3;
        let end = start.checked_add(len)?;
        if end > body.len() {
            return None;
        }
        if t == tag {
            return Some(body[start..end].to_vec());
        }
        i = end;
    }
    None
}

/// The four steps the stock bar draws: RSRP thresholds for the generations
/// that report RSRP (4G/5G), RSSI for the rest — the same cutovers AERA
/// uses, so a 5G cell does not read as empty on a −100 dBm RSRP.
pub fn bars_of_rsrp(rat: &str, dbm: i32) -> u32 {
    let rsrp = matches!(rat, "4G" | "5G" | "LTE" | "5G NR");
    if rsrp {
        match dbm {
            d if d >= -95 => 4,
            d if d >= -105 => 3,
            d if d >= -115 => 2,
            d if d >= -125 => 1,
            _ => 0,
        }
    } else {
        match dbm {
            d if d >= -75 => 4,
            d if d >= -85 => 3,
            d if d >= -95 => 2,
            d if d >= -105 => 1,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_get_signal_info_body_is_read_the_way_aera_reads_it() {
        // NR RSRP −90 dBm at TLV 0x17 (i16 LE).
        let mut body = vec![0x02, 0x02, 0x00, 0x01, 0x00];
        body.extend_from_slice(&[0x17, 0x02, 0x00, 0xa6, 0xff]);
        assert_eq!(signal_of(&body), Some(("5G", -90, 4)), "−90 dBm RSRP is four bars");

        // LTE RSRP at offset 2 of TLV 0x14: −100 dBm.
        let mut body = vec![0x02, 0x02, 0x00, 0x01, 0x00];
        body.extend_from_slice(&[0x14, 0x04, 0x00, 0x00, 0x00, 0x9c, 0xff]);
        assert_eq!(signal_of(&body), Some(("4G", -100, 3)), "−100 dBm RSRP is three bars");

        // NR sentinel 0x8000 falls through to LTE.
        let mut body = vec![0x02, 0x02, 0x00, 0x01, 0x00];
        body.extend_from_slice(&[0x17, 0x02, 0x00, 0x00, 0x80]);
        body.extend_from_slice(&[0x14, 0x04, 0x00, 0x11, 0x00, 0x91, 0xff]);
        assert_eq!(signal_of(&body), Some(("4G", -111, 2)), "inactive NR falls through to LTE");

        // Nothing in range: no sample.
        let body = vec![0x02, 0x02, 0x00, 0x01, 0x00];
        assert_eq!(signal_of(&body), None);

        // Old GET_SIG_INFO shape must not be mistaken for a level.
        let body = vec![0x02, 0x02, 0x00, 0x01, 0x00, 0x01, 0x04, 0x00, 0x08, 0xab, 0x00, 0x00];
        assert_eq!(signal_of(&body), None, "GET_SIG_INFO bytes are not a GetSignalInfo body");
    }

    #[test]
    fn bars_follow_rsrp_for_the_generations_that_report_it() {
        assert_eq!(bars_of_rsrp("5G", -90), 4);
        assert_eq!(bars_of_rsrp("4G", -100), 3);
        assert_eq!(bars_of_rsrp("4G", -130), 0);
        assert_eq!(bars_of_rsrp("3G", -80), 3);
        assert_eq!(bars_of_rsrp("2G", -70), 4);
    }
}
