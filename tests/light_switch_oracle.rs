//! Compares Light Switch's schedule with PowerToys' own code, recorded by `oracle/light_switch/build.sh`.
use serde_json::{Value, json};
use toysrust::schedule::*;

struct Fake {
    themes: [Option<bool>; 2],
    night: Option<bool>,
    broken: bool,
    announced: Vec<bool>,
    busy: bool,
}
impl World for Fake {
    fn themes(&self) -> [Option<bool>; 2] {
        self.themes
    }
    fn set_themes(&mut self, light: [Option<bool>; 2]) {
        if !self.broken {
            self.themes = [0, 1].map(|i| light[i].or(self.themes[i]));
        }
    }
    fn night_light(&self) -> Option<bool> {
        self.night
    }
    fn busy(&self) -> bool {
        self.busy
    }
    fn sun(&mut self, _: (f64, f64), day: i64) -> (i32, i32) {
        (300 + (day % 7) as i32 * 20, 1100 - (day % 5) as i32 * 30)
    }
    fn applied(&mut self, light: bool) {
        self.announced.push(light);
    }
}

fn config(c: &Value) -> Config {
    let int = |i: usize| c[i].as_i64().unwrap() as i32;
    let mode = [Mode::Off, Mode::FixedHours, Mode::SunsetToSunrise, Mode::FollowNightLight][int(0) as usize];
    let sun = mode == Mode::SunsetToSunrise;
    Config {
        mode,
        place: Config::parse_place(c[1].as_str().unwrap(), c[2].as_str().unwrap()),
        light: if sun { 0 } else { int(3) },
        dark: if sun { 0 } else { int(4) },
        sunrise_offset: int(5),
        sunset_offset: int(6),
        system: c[7].as_bool().unwrap(),
        apps: c[8].as_bool().unwrap(),
    }
}

#[test]
fn matches_powertoys() {
    let (mut places, mut steps) = (0, 0);
    for line in include_str!("data/light_switch.jsonl").lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        if let Some(place) = v.get("place") {
            let date = [0, 1, 2].map(|i| v["date"][i].as_i64().unwrap() as i32);
            let got = sun_times((place[0].as_f64().unwrap(), place[1].as_f64().unwrap()), date.into(), v["bias"].as_i64().unwrap() as i32);
            assert_eq!(json!([got.0, got.1]), v["out"], "{line}");
            places += 1;
            continue;
        }
        let (mut s, mut settings) = (Schedule::default(), Config::default());
        for (n, step) in v.as_array().unwrap().iter().enumerate() {
            let now = step[1].as_i64().unwrap();
            let mut w = Fake { themes: [step[2].as_bool(), step[3].as_bool()], night: step[4].as_bool(), broken: step[5] == true, announced: vec![], busy: false };
            if step[6].is_array() {
                settings = config(&step[6]);
            }
            match step[0].as_str().unwrap() {
                "toggle" => s.toggle(now, &mut w),
                "night" => s.night_light_changed(now, &mut w),
                _ => s.update(settings, now, &mut w),
            }
            let mut got = vec![json!(w.themes[SYSTEM]), json!(w.themes[APPS]), json!(s.manual), json!(s.light), json!(s.dark)];
            got.extend(w.announced.iter().map(|b| json!(b)));
            assert_eq!(json!(got), step[7], "step {n}: {step}\nprevious: {}\n{settings:?}", v[n.saturating_sub(1)]);
            steps += 1;
        }
    }
    println!("{places} sunrises and sunsets, {steps} steps");
    assert!(places == 600 && steps == 6000, "recording is incomplete");
}

#[test]
fn wakes_only_when_something_changes() {
    let (mut w, noon) = (Fake { themes: [Some(true); 2], night: Some(false), broken: false, announced: vec![], busy: false }, 1440 * 100 + 720);
    let mut next = |mode, at| {
        let mut s = Schedule::default();
        s.update(Config { mode, place: Some((40., -3.)), light: 480, dark: 1200, system: true, apps: true, ..Default::default() }, at, &mut w);
        s.next(at)
    };
    assert_eq!(next(Mode::Off, noon), None);
    assert_eq!(next(Mode::FollowNightLight, noon), None);
    assert_eq!(next(Mode::FixedHours, noon), Some(480));
    assert_eq!(next(Mode::FixedHours, noon + 480), Some(720));
    assert_eq!(next(Mode::FixedHours, noon - 241), Some(1));
    // Day 100: dawn at 340, dusk at 1100.
    assert_eq!(next(Mode::SunsetToSunrise, noon), Some(380));
    assert_eq!(next(Mode::SunsetToSunrise, noon + 400), Some(320));
}

#[test]
fn reads_settings_and_registry() {
    assert_eq!(Config::parse_place("40.4", " -3.7"), Some((40.4, -3.7)));
    for (lat, lon) in [("0.0", "0.0"), ("", ""), ("91", "0"), ("0", "-181"), ("x", "1"), ("NaN", "1")] {
        assert_eq!(Config::parse_place(lat, lon), None, "{lat},{lon}");
    }
    let mut data = [0u8; 43];
    assert_eq!(night_light_on(&data), Some(false));
    data[23] = 0x10;
    assert_eq!(night_light_on(&data), Some(true));
    data[24] = 1;
    assert_eq!(night_light_on(&data), Some(false));
    assert_eq!(night_light_on(&data[..24]), None);
}

#[test]
fn waits_until_nothing_is_disturbed() {
    let (mut w, day) = (Fake { themes: [Some(true); 2], night: None, broken: false, announced: vec![], busy: true }, 1440 * 100);
    let config = Config { mode: Mode::FixedHours, light: 480, dark: 1200, system: true, apps: true, ..Default::default() };
    let mut s = Schedule::default();
    s.update(config, day + 1190, &mut w);
    assert!(!s.waiting, "there was nothing to change yet");
    s.update(config, day + 1200, &mut w);
    s.update(config, day + 1201, &mut w);
    assert!(s.waiting && !s.manual && w.themes == [Some(true); 2]);
    w.busy = false;
    s.update(config, day + 1202, &mut w);
    assert!(!s.waiting && w.themes == [Some(false); 2] && w.announced == [false]);
    // The shortcut does not wait, and what it chose stays.
    w.busy = true;
    s.toggle(day + 1203, &mut w);
    s.update(config, day + 1204, &mut w);
    assert!(!s.waiting && s.manual && w.themes == [Some(true); 2]);
    // Nor does it when a change is waiting: the theme it leaves is the one of the schedule.
    s.update(config, day + 1440 + 480, &mut w);
    s.update(config, day + 1440 + 1200, &mut w);
    assert!(s.waiting);
    s.toggle(day + 1440 + 1201, &mut w);
    assert!(!s.waiting && !s.manual && w.themes == [Some(false); 2]);
}
