use super::*;
use core::fmt::Write;

/// Fixed room for one message, so the test runs without `alloc`.
struct Message {
    bytes: [u8; 96],
    len: usize,
}

impl Write for Message {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(core::fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn says(error: &dyn core::error::Error, expected: &str) {
    let mut message = Message {
        bytes: [0; 96],
        len: 0,
    };
    write!(message, "{error}").unwrap();
    assert_eq!(&message.bytes[..message.len], expected.as_bytes());
}

#[test]
fn each_error_says_what_is_wrong() {
    says(
        &EncodeError::FieldOutOfRange { field: "vic" },
        "vic cannot be written as given",
    );
    says(
        &EncodeError::OutsideStandard {
            field: "maxscl",
            value: Some(100_001),
            window: Some(1),
        },
        "maxscl 100001 in window 1 is outside the standard or a rule of the options",
    );
    says(
        &EncodeError::OutsideStandard {
            field: "windows.count",
            value: None,
            window: None,
        },
        "windows.count is outside the standard or a rule of the options",
    );
    says(
        &EncodeError::DataBeyondCount { field: "windows" },
        "windows holds data past its count",
    );
    says(
        &EncodeError::BufferTooSmall { needed: 40 },
        "the buffer is too short: 40 bytes are needed",
    );
    says(
        &DecodeError::Truncated { claimed: 28 },
        "the packet claims 28 payload bytes, more than it holds",
    );
    says(
        &DecodeError::UnsupportedVersion { found: 3 },
        "version 3 cannot be read",
    );
    says(
        &DecodeError::LengthTooShort {
            length: 4,
            needed: 13,
        },
        "length 4 is shorter than the 13 needed",
    );
    for (fault, expected) in [
        (
            PayloadFault::TooShort,
            "the metadata ends before what it says it holds",
        ),
        (
            PayloadFault::NoWindows,
            "the metadata has a window count of 0",
        ),
        (
            PayloadFault::TableTooLarge,
            "a peak luminance table is over 25 by 25",
        ),
    ] {
        says(&DecodeError::MalformedPayload { fault }, expected);
    }
}

#[test]
fn each_assembly_error_says_what_is_wrong() {
    let (length, received) = (50, 21);
    for (error, expected) in [
        (
            EmpAssemblyError::BufferTooSmall { needed: 136 },
            "the set needs 136 bytes",
        ),
        (
            EmpAssemblyError::NoFirstPacket { sequence_index: 3 },
            "packet 3 of a set with no first packet",
        ),
        (
            EmpAssemblyError::OutOfOrder {
                expected: 1,
                found: 2,
            },
            "packet 2 where 1 was due",
        ),
        (
            EmpAssemblyError::Incomplete { length, received },
            "the last packet came after 21 of 50 bytes",
        ),
        (
            EmpAssemblyError::Unfinished { length, received },
            "no last packet, after 21 of 50 bytes",
        ),
        (
            EmpAssemblyError::DroppedSets { count: 2 },
            "2 sets were dropped",
        ),
    ] {
        says(&error, expected);
    }
}
