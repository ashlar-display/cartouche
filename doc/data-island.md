# Data island packets

`decode_packet` takes any 31-byte data island packet: HB0 to HB2, then 28 body bytes,
without error correction. Types from 0x80 are InfoFrames and decode as `decode`
does. Below 0x80 there is no version, length or checksum, and the body is
four subpackets of seven bytes. A type that is not recognised is
`DataIslandPacket::Unknown`, which holds the whole packet; `InfoFrame::Unknown` sends it
unchanged.

## General Control Packet (0x03)

| Field           | Where      | Notes |
|-----------------|------------|-------|
| `set_avmute`    | SB0 bit 0  | |
| `clear_avmute`  | SB0 bit 4  | |
| `color_depth`   | SB1 bits 0–3 | 0 not indicated, 4 = 24, 5 = 30, 6 = 36, 7 = 48 bits per pixel; other codes `Reserved`. |
| `packing_phase` | SB1 bits 4–7 | 0 is phase 4, 1–3 are phases 1–3. Senders give 0 with no colour depth; another value is warned. |
| `default_phase` | SB2 bit 0  | |

SB0 to SB2 are the first three body bytes. The subpacket is sent four times; decoding reads
the first and warns with `SubpacketsDiffer` if another differs. Senders use both code 0 and
code 4 for 24 bits per pixel, so they stay distinct, and
`GcpColorDepth::bits_per_pixel` gives 24 for both. No sender surveyed sets both AVMUTE
flags; a packet with both is warned, when read and when written, and not refused.

## Audio Clock Regeneration (0x01)

| Field | Where | Notes |
|-------|-------|-------|
| `cts` | SB1 bits 0–3, SB2, SB3 | 20 bits, high byte first. |
| `n`   | SB4 bits 0–3, SB5, SB6 | 20 bits, high byte first. |

The subpacket is sent four times, as for the General Control Packet. The values to send are
the caller's.

## ACP (0x04)

`acp_type` is HB1 and `data` is the 28 body bytes. What the type values mean and what each
body holds are not known from public sources, so neither is interpreted.

## ISRC1 (0x05) and ISRC2 (0x06)

A UPC, EAN or ISRC code of up to 32 bytes: the first 16 in ISRC1, the rest in ISRC2, which
follows when ISRC1's `continued` is set. Each is at the start of the body.

| ISRC1 field | Where | Notes |
|-------------|-------|-------|
| `status`    | HB1 bits 0–2 | Its values are not known from two public sources. |
| `valid`     | HB1 bit 6 | See below. |
| `continued` | HB1 bit 7 | See below. |

Two public implementations have the flags so; one register map has them the other way round.
`decode_packet_with` takes `PacketOptions::isrc_flag_order`, and the value carries the order,
so it is written as it was read.

## Gamut metadata (0x0A)

| Field                    | Where        |
|--------------------------|--------------|
| `affected_gamut_seq_num` | HB1 bits 0–3 |
| `gbd_profile`            | HB1 bits 4–6 |
| `next_field`             | HB1 bit 7    |
| `current_gamut_seq_num`  | HB2 bits 0–3 |
| `packet_sequence`        | HB2 bits 4–5 |
| `no_current_gbd`         | HB2 bit 7    |
| `data`                   | the 28 body bytes |

The body is not interpreted: which profiles give it a length and checksum, and the layout of
the boundary data, are not known from two public sources.

## Extended Metadata Packets (0x7F)

A set of extended metadata runs over one or more packets. `EmpPacket` is one of them.

| Field            | Where     |
|------------------|-----------|
| `first`          | HB1 bit 7 |
| `last`           | HB1 bit 6 |
| `sequence_index` | HB2       |
| `body`           | the 28 body bytes |

HB2 is the packet's place in its set, not a length, and there is no checksum. HB1's other
bits are warned if set.

`EmpSet` writes a whole set: the header in the first body, then the data, 21 bytes in the
first packet and 28 in each later one. `EmpAssembler` reads one back.

| `EmpSetHeader` field | Where in the first body |
|----------------------|-------------------------|
| `new`                | PB0 bit 7 |
| `end`                | PB0 bit 6 |
| `data_set_type`      | PB0 bits 4–5: 0 periodic pseudo-static, 1 periodic dynamic, 2 unique |
| `afr`                | PB0 bit 3 |
| `vfr`                | PB0 bit 2 |
| `sync`               | PB0 bit 1 |
| `organization_id`    | PB2: 0 vendor, 1 HDMI, 2 CTA, 3 VESA |
| `data_set_tag`       | PB3 and PB4, high byte first |

PB5 and PB6 are the data's length, high byte first, counting data bytes only. A set has at
most 256 packets, so 7161 data bytes; longer data is refused, as how senders split it is
not known. The bytes after the data in the last packet are zero, or with
`EmpPadding::KeepPrevious` those of the packet before, as one sender leaves them.

### Reading a set

`EmpAssembler` takes the packets one at a time and collects the data in a buffer the caller
lends. A set runs from the packet marked first to the one marked last. Call `finish` after
the last packet there is, or a set that lost its last one goes unreported.

| Case | `BrokenSets::Reject` (default) | `BrokenSets::Accept` |
|------|--------------------------------|----------------------|
| sequence index out of order | error | warning; the data in the order it arrived |
| last packet before the data is complete | error | warning; the data so far |
| no last packet (`finish`) | error | warning; the data so far |
| no last packet, and a new first packet | dropped, and reported | dropped, and reported: its data is gone |
| no first packet | error | error: there is no header to read |
| length over the buffer | error | error |

After an error the set's other packets are passed over, as long as their sequence index
advances. One that does not is taken to be of another set whose first packet was lost, so a
late or repeated packet gives a second error. A first packet while
a set is open drops that set: the next set returned warns of it, or `finish` gives an error. Reserved bits of PB0 and PB1 and
non-zero bytes after the data are warned.

A packet names no set, only its place in one. When one set's last packets and the next one's
first are lost together, the two are reported as one set out of order, or, if the index
happens to follow on, joined into one with no sign. No organization ID or data set tag makes a set
an error.

### Video timing set (organization ID 1, data set tag 1)

`Vtem` is one packet, for variable refresh rate and quick media switching. `decode` reads a
set's data, and `decode_packet` the whole packet: the way to have the base timing that most
senders leave past the length of a set of length 0. `EmpAssembler` warns of those bytes with
`DataAfterLength` and does not keep them.

| Field                       | Where in the data |
|-----------------------------|-------------------|
| `vrr_enable`                | byte 0 bit 0 |
| `m_const`                   | byte 0 bit 1 |
| `qms_enable`                | byte 0 bit 2 |
| `fva_factor`, less one      | byte 0 bits 4–7 |
| `base_vertical_front_porch` | byte 1 |
| `reduced_blanking`          | byte 2 bit 2 |
| `next_transfer_rate`        | byte 2 bits 3–7 |
| `base_refresh_rate`         | byte 2 bits 0–1, then byte 3 |

`header()` gives VFR, sync for QMS only, and new and end clear; senders differ on new, end
and the sync of the set that turns VRR off, so `into_packets_with` takes any header. The
length is 0 when VRR, QMS and FVA are all off (`VtemEmptyWhen::AllZero`: only when every
field is), and the base timing is written into the packet either way. VRR with QMS, and
QMS with an FVA factor, are warned: no sender does either.

### Compressed video transport set (organization ID 1, data set tag 2)

`Cvtem` is six packets: the 128 bytes of the picture parameter set, then the horizontal
front porch, sync width, back porch and the active bytes of a line, each two bytes, low
byte first. `header()` gives sync and VFR, with new and end clear.

## SPD InfoFrame (0x83)

An InfoFrame, so `decode` takes it too. Version 1, length 25.

| Field                 | Where      | Notes |
|-----------------------|------------|-------|
| `vendor_name`         | PB1–PB8    | Bytes; a short name is filled with zeros. |
| `product_description` | PB9–PB24   | As above. |
| `source`              | PB25       | 0 unknown to 13 portable media player; other codes `Reserved`. |

Another version or a length under 25 is an error. A longer frame is read and warned with
`LongerThanContent`, and non-zero bytes after PB25 with `ReservedBitsSet`, so a caller can
be as strict as it likes. Whether the names are limited to 7 bits is not settled: every byte
is kept, and a set bit 7 is warned.

AMD's FreeSync data uses the same type code, with `1A 00 00` in PB1–PB3 and versions and
lengths of its own. It decodes to `InfoFramePacket::AmdFreeSync`, which holds the whole
packet; its content is not read.

## HDMI 1.4 Vendor-Specific InfoFrame (0x81, OUI `03 0C 00`)

An InfoFrame, so `decode` takes it too. Version 1. `video_format` is PB4 bits 5–7.

| `HdmiVideoFormat`    | Code | Fields | Length |
|----------------------|------|--------|--------|
| `None`               | 0    | | 4 |
| `ExtendedResolution` | 1    | `hdmi_vic` in PB5 | 5 |
| `Stereo`             | 2    | structure in PB5 bits 4–7, metadata present in bit 3 | 5 |
| `Stereo`, structure 8 (side by side half) and up | 2 | and `ext_data` in PB6 bits 4–7 | 6 |
| `Reserved`           | 3–7  | | 4 |

3D metadata is every byte from after those fields to the end of the frame, carried as it is:
public sources disagree on its header byte. A length that ends before the format's fields is
an error. A longer frame, as some senders write, is read and warned with
`LongerThanContent`, and non-zero bytes after the content with `ReservedBitsSet`.

Dolby Vision is signalled with the same OUI and a length of 24. It decodes to
`InfoFramePacket::DolbyVisionVsif`, which holds the whole packet, since the length is the
signal and writing the HDMI 1.4 fields alone would lose it; `HdmiVsi::decode` reads the
video format it also carries. Telling it apart by the length alone is a choice. `HdmiVsi`
refuses to write a frame of that length.
