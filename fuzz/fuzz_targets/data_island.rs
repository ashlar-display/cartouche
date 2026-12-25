#![no_main]

use cartouche::data_island::{
    BrokenSets, Cvtem, DataIslandPacket, EmpAssembler, EmpAssemblerOptions, EmpPacket, Vtem,
};
use cartouche::decode_packet;
use cartouche::encode::IntoPackets;
use cartouche::frame::{InfoFrame, InfoFramePacket};
use libfuzzer_sys::fuzz_target;

/// The packet a decoded value is sent as, or `None` where it is not sent on its own.
fn encode(value: DataIslandPacket) -> Option<[u8; 31]> {
    fn first<F: IntoPackets>(frame: F) -> Option<[u8; 31]> {
        let mut encoded = frame.into_packets().expect("a decoded value encodes");
        encoded.value.next()
    }
    match value {
        DataIslandPacket::GeneralControl(v) => first(v),
        DataIslandPacket::AudioClockRegeneration(v) => first(v),
        DataIslandPacket::Acp(v) => first(v),
        DataIslandPacket::Isrc1(v) => first(v),
        DataIslandPacket::Isrc2(v) => first(v),
        DataIslandPacket::GamutMetadata(v) => first(v),
        DataIslandPacket::ExtendedMetadata(v) => first(v),
        DataIslandPacket::Unknown { packet } => first(InfoFrame::Unknown { packet }),
        DataIslandPacket::InfoFrame(frame) => match frame {
            InfoFramePacket::Avi(v) => first(v),
            InfoFramePacket::Audio(v) => first(v),
            InfoFramePacket::HdrStatic(v) => first(v),
            InfoFramePacket::Spd(v) => first(v),
            InfoFramePacket::HdmiVsi(v) => first(v),
            // More anchors than the frame has bytes for are read, and refused on the way out.
            InfoFramePacket::Hdr10PlusVsif(v) if v.anchor_count > 9 => {
                assert!(v.into_packets().is_err());
                None
            }
            InfoFramePacket::Hdr10PlusVsif(v) => first(v),
            InfoFramePacket::HdmiForumVsi(v) => first(v),
            InfoFramePacket::AmdFreeSync { packet }
            | InfoFramePacket::DolbyVisionVsif { packet }
            | InfoFramePacket::Unknown { packet } => {
                first(InfoFrame::Unknown { packet })
            }
            _ => None,
        },
        _ => None,
    }
}

/// The input as a stream of packets of sets, three bytes of header and body each.
fn assemble(data: &[u8], broken_sets: BrokenSets) {
    let mut buffer = [0u8; 512];
    let mut options = EmpAssemblerOptions::default();
    options.broken_sets = broken_sets;
    let mut assembler = EmpAssembler::new(&mut buffer, options);
    for chunk in data.chunks(31) {
        let mut body = [0u8; 28];
        let rest = chunk.get(2..).unwrap_or_default();
        let n = rest.len().min(28);
        body[..n].copy_from_slice(&rest[..n]);
        let flags = chunk[0];
        let mut packet = EmpPacket::default();
        packet.first = flags & 0x80 != 0;
        packet.last = flags & 0x40 != 0;
        // Small, so that streams often run in order.
        packet.sequence_index = chunk.get(1).copied().unwrap_or(0) % 8;
        packet.body = body;
        let _ = Vtem::decode_packet(&packet);
        if let Ok(Some(set)) = assembler.push(&packet) {
            let _ = Vtem::decode(set.value.data);
            let _ = Cvtem::decode(set.value.data);
        }
    }
    // An unfinished set, then the dropped ones.
    let _ = assembler.finish().is_ok();
    let _ = assembler.finish().is_ok();
    assert!(matches!(assembler.finish(), Ok(None)));
}

fuzz_target!(|data: &[u8]| {
    assemble(data, BrokenSets::Reject);
    assemble(data, BrokenSets::Accept);

    let mut packet = [0u8; 31];
    let n = data.len().min(31);
    packet[..n].copy_from_slice(&data[..n]);

    if let Ok(decoded) = decode_packet(&packet) {
        if let Some(sent) = encode(decoded.value.clone()) {
            let again = decode_packet(&sent).expect("an encoded packet decodes");
            assert_eq!(again.value, decoded.value);
        }
    }
});
