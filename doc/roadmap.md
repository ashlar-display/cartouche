# Roadmap

What each release contains is in the [changelog](../CHANGELOG.md); this page is about
what comes next.

## Planned

### Extended Metadata Packets

EMPs (VTEM, CVTEM) join `decode_packet`. An EMP carries no InfoFrame checksum, its HB1 holds
first and last flags and its HB2 a sequence index (Xilinx's
`v_hdmi_common/src/xv_hdmic.c`, `XV_HdmiC_GenerateCvtem`; Amlogic's
`hdmitx21/hw/hdmi_tx_pktmgmt.c`); an EMP spans several packets, so a separate stateful
assembler collects a sequence, as Dynamic HDR decoding already does. Until then an EMP is
`DataIslandPacket::Unknown`.

### Private warning storage

At the next breaking release, `Decoded<T, W>` gets the same API in every build, `alloc`
adding methods only.

### Dynamic HDR framing

cartouche encodes Dynamic HDR as a type-0x20 InfoFrame with a per-packet checksum. If it is
carried in EMPs instead, it moves onto the EMP layer and `IntoPackets` changes. No public
source examined shows the framing yet; it is settled once two do.

### Broader test corpus

Real-world captured InfoFrame packets from hardware, providing regression coverage and
confidence for future changes to field decoding.
