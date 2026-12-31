//! The time zones of the world, as this machine knows them. Where it has no list of them, or an older one that lacks a
//! name, the list inside the program counts.

use hopper_domain::routines::Zones;
use jiff::Timestamp;
use jiff::tz::TimeZone;

pub struct SystemZones;

impl Zones for SystemZones {
    fn own(&self) -> Option<String> {
        TimeZone::try_system().ok()?.iana_name().map(str::to_owned)
    }

    fn find(&self, name: &str) -> Option<String> {
        TimeZone::get(name).ok()?.iana_name().map(str::to_owned)
    }

    fn offset(&self, name: &str, at: i64) -> Option<i64> {
        let zone = TimeZone::get(name).ok()?;
        let at = Timestamp::from_millisecond(at).ok()?;
        Some(i64::from(zone.to_offset(at).seconds()) * 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * 60 * 1000;

    #[test]
    fn a_zone_says_how_far_it_is_ahead_on_both_sides_of_a_change() {
        // 28 March 2027, 01:00 UTC, and 14 March 2027, 10:00 UTC.
        for (zone, change, before, after) in [
            ("Europe/Berlin", 1_806_195_600_000, HOUR, 2 * HOUR),
            (
                "America/Los_Angeles",
                1_805_018_400_000,
                -8 * HOUR,
                -7 * HOUR,
            ),
        ] {
            assert_eq!(SystemZones.offset(zone, change - 1), Some(before), "{zone}");
            assert_eq!(SystemZones.offset(zone, change), Some(after), "{zone}");
        }
        let kolkata = SystemZones.offset("Asia/Kolkata", 0);
        assert_eq!(kolkata, Some(11 * HOUR / 2));
    }

    #[test]
    fn a_name_is_found_as_it_is_usually_written_or_not_at_all() {
        let found = SystemZones.find("europe/berlin");
        assert_eq!(found.as_deref(), Some("Europe/Berlin"));
        for wrong in ["", "Berlin", "Europe/Nowhere", "../etc/passwd", "+02:00"] {
            assert_eq!(SystemZones.find(wrong), None, "{wrong:?}");
            assert_eq!(SystemZones.offset(wrong, 0), None, "{wrong:?}");
        }
    }

    #[test]
    fn the_machines_own_zone_can_be_found_by_its_name() {
        // A machine may not say where it is.
        if let Some(own) = SystemZones.own() {
            assert_eq!(SystemZones.find(&own), Some(own));
        }
    }
}
