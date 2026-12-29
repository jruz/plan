use serde::Serialize as _;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PhaseId {
    pub major: usize,
    pub minor: Option<usize>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("expected a positive phase number N or N.N")]
    Invalid,
}

#[derive(Default)]
pub struct Sequence {
    group: Option<usize>,
    major: usize,
    minor: usize,
}

pub fn label(id: PhaseId) -> String {
    let major = id.major;
    match id.minor {
        Some(minor) => format!("{major}.{minor}"),
        None => major.to_string(),
    }
}

pub fn serialize<S>(id: &PhaseId, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    if id.minor.is_some() {
        let digits = label(*id);
        serializer.serialize_str(&digits)
    } else {
        id.major.serialize(serializer)
    }
}

pub fn parse(text: &str) -> Result<PhaseId, Error> {
    read(text).ok_or(Error::Invalid)
}

fn component(text: &str) -> Option<usize> {
    if text.is_empty() || text.starts_with('0') {
        return None;
    }
    text.bytes().try_fold(0_usize, |number, byte| {
        if !byte.is_ascii_digit() {
            return None;
        }
        let digit = usize::from(byte - b'0');
        number.checked_mul(10)?.checked_add(digit)
    })
}

pub fn read(text: &str) -> Option<PhaseId> {
    let (major, minor) = match text.split_once('.') {
        Some((major, minor)) => {
            let value = component(minor)?;
            (major, Some(value))
        }
        None => (text, None),
    };
    Some(PhaseId {
        major: component(major)?,
        minor,
    })
}

pub const fn single(major: usize) -> PhaseId {
    PhaseId { major, minor: None }
}

pub fn consecutive(left: PhaseId, right: PhaseId) -> bool {
    match (left.minor, right.minor) {
        (None, None) => left.major.checked_add(1) == Some(right.major),
        (Some(first), Some(second)) => {
            left.major == right.major && first.checked_add(1) == Some(second)
        }
        _ => false,
    }
}

pub fn advance(sequence: &mut Sequence, id: Option<PhaseId>) -> PhaseId {
    let group = id
        .filter(|number| number.minor.is_some())
        .map(|number| number.major);
    if group.is_none() || group != sequence.group {
        sequence.major += 1;
        sequence.minor = 0;
    }
    sequence.group = group;
    sequence.minor += 1;
    PhaseId {
        major: sequence.major,
        minor: group.is_some().then_some(sequence.minor),
    }
}
