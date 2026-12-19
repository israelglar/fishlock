//! Calendar events: special things on special days (spec 2026-12-19-calendar-events-design.md).
//! Pure: the saver measures the local time once (`daylight::local_clock`) and everything here is
//! a function of that, the seed and the step, so every saver of a lock agrees.
pub mod clock;
pub mod dates;
pub mod fireworks;
pub mod moon;
pub mod schedule;

pub use fireworks::{fireworks, Burst, Spark};
pub use moon::{moonlight, nearest_full};
pub use dates::{is_birthday, month_day, parse_dates, MonthDay};
pub use clock::{civil_from_days, days_from_civil, parse_now, Date, LocalClock, DAY};
pub use schedule::{schedule, Advent, Events, Window};
