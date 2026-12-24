# Data island packets

`decode_packet` takes any 31-byte data island packet: HB0 to HB2, then 28 body bytes,
without error correction. Types from 0x80, and the Dynamic HDR type 0x20, are InfoFrames and
decode as `decode` does. Below 0x80 there is no version, length or checksum, and the body is
four subpackets of seven bytes. A type that is not recognised is
`DataIslandPacket::Unknown`, which holds the whole packet; `InfoFrame::Unknown` sends it
unchanged.

## General Control Packet (0x03)

| Field           | Where      | Notes |
|-----------------|------------|-------|
| `set_avmute`    | SB0 bit 0  | |
| `clear_avmute`  | SB0 bit 4  | |
| `color_depth`   | SB1 bits 0–3 | 0 not indicated, 4 = 24, 5 = 30, 6 = 36, 7 = 48 bits per pixel; other codes `Reserved`. |
| `packing_phase` | SB1 bits 4–7 | 0 is phase 4, 1–3 are phases 1–3. |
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
