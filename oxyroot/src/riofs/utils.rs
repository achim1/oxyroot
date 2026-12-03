use crate::riofs::Error;
use chrono::{DateTime, Datelike, Timelike, Utc};

pub fn decode_name_cycle(namecycle: &str) -> Result<(&str, Option<i32>), Error> {
    let Some((name, cycle)) = namecycle.split_once(';') else {
        return Ok((namecycle, None));
    };
    // ROOT uses 9999 to request the latest cycle.
    match cycle.parse::<i16>() {
        Ok(9999) => Ok((name, None)),
        Ok(cycle) if cycle > 0 => Ok((name, Some(i32::from(cycle)))),
        _ => Err(Error::CantDecodeNameCycle(namecycle.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_explicit_and_latest_cycles() -> Result<(), Error> {
        assert_eq!(decode_name_cycle("tree")?, ("tree", None));
        assert_eq!(decode_name_cycle("tree;9999")?, ("tree", None));
        assert_eq!(decode_name_cycle("tree;2")?, ("tree", Some(2)));
        assert!(decode_name_cycle("tree;").is_err());
        assert!(decode_name_cycle("tree;2;3").is_err());
        Ok(())
    }
}

pub(crate) fn now() -> DateTime<Utc> {
    //Utc::now()
    // FIXME: use chrono::Utc::now() when debug is done
    DateTime::from_timestamp(1657861095, 0).unwrap()
}

pub(crate) fn datetime_to_u32(datetime: DateTime<Utc>) -> u32 {
    let year = datetime.year() as u32;
    let month = datetime.month();
    let day = datetime.day();
    let hour = datetime.hour();
    let minute = datetime.minute();
    let second = datetime.second();

    if year < 1995 {
        panic!("year {} is less than 1995", year);
    }

    ((year - 1995) << 26) | (month << 22) | (day << 17) | (hour << 12) | (minute << 6) | second
}
