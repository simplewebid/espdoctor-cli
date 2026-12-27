use super::import::Rec;
use crate::error::{Result, err};
pub fn timing(r: &Rec, n: &str) -> Result<String> {
    let b = r.digital(n)?;
    let (mut rising, mut falling, mut last, mut rise, mut highs, mut lows, mut cycles) =
        (0, 0, None, None, vec![], vec![], vec![]);
    let mut high = None;
    let mut incomplete = 0;
    let mut unknown = false;
    for (i, &v) in b.iter().enumerate() {
        if v < 0 {
            unknown = true;
            continue;
        }
        let left = i == 0 || b[i - 1] < 0;
        let right = i + 1 == b.len() || b[i + 1] < 0;
        if left {
            incomplete += 1;
        }
        if right {
            let k = b[..=i].iter().rposition(|&x| x != v);
            if k.is_some_and(|j| b[j] >= 0) {
                incomplete += 1;
            }
        }
    }
    for i in 1..b.len() {
        if b[i] == b[i - 1] {
            continue;
        }
        let t = r.time[i];
        if b[i] < 0 || b[i - 1] < 0 {
            last = None;
            rise = None;
            high = None;
            continue;
        }
        if let Some(p) = last {
            let len = t - p;
            if b[i] == 0 {
                highs.push(len);
                high = Some(len);
            } else {
                lows.push(len);
            }
        }
        last = Some(t);
        if b[i] == 1 {
            rising += 1;
            if let (Some(p), Some(h)) = (rise, high) {
                cycles.push((t - p, h));
            }
            rise = Some(t);
            high = None;
        } else {
            falling += 1;
        }
    }
    let mut s = format!(
        "{n}: rising={rising} falling={falling} complete_cycles={} incomplete pulses={incomplete}; unknown states={unknown}",
        cycles.len()
    );
    for (k, v) in [("high", highs), ("low", lows)] {
        if !v.is_empty() {
            s += &format!(
                "\n{k} width mean {:.2} ns; min/max {} / {} ns",
                v.iter().sum::<u64>() as f64 / v.len() as f64,
                v.iter().min().unwrap(),
                v.iter().max().unwrap()
            );
        }
    }
    if cycles.is_empty() {
        s += "\nFrequency and duty unavailable: no complete rise-to-rise cycle."
    } else {
        let sum = cycles.iter().map(|p| p.0).sum::<u64>() as f64;
        let period = sum / cycles.len() as f64;
        s += &format!(
            "\nperiod {period:.2} ns; frequency {:.3} Hz; duty {:.2}%; period range {}..{} ns",
            1e9 / period,
            100. * cycles.iter().map(|p| p.1).sum::<u64>() as f64 / sum,
            cycles.iter().map(|p| p.0).min().unwrap(),
            cycles.iter().map(|p| p.0).max().unwrap()
        );
    }
    Ok(s)
}
pub fn wave(r: &Rec, names: &str, w: usize, ascii: bool) -> Result<String> {
    if !(4..=200).contains(&w) {
        return err("Width must be 4..200 columns");
    };
    let (a, z) = (r.time[0], *r.time.last().unwrap());
    let mut s = format!("{a} .. {z} ns | {w} time bins; * multiple changes, ? unknown");
    if names.split(',').count() > 16 {
        return err("Too many selected channels");
    }
    for n in names.split(',') {
        let b = r.digital(n)?;
        let mut cells = vec![(0, 0i8); w];
        let mut state = b[0];
        for i in 1..b.len() {
            if b[i] != b[i - 1] {
                let j = (((r.time[i] - a) as u128 * w as u128 / (z - a).max(1) as u128) as usize)
                    .min(w - 1);
                cells[j].0 += 1;
                cells[j].1 = b[i];
            }
        }
        s += &format!("\n{n} ");
        for (c, v) in cells {
            if c > 0 {
                state = v;
            }
            s.push(match (c, state) {
                (2.., _) => '*',
                (_, -1) => '?',
                (1, _) => '|',
                (_, 0) => '_',
                _ if ascii => '-',
                _ => '‾',
            });
        }
    }
    Ok(s)
}
pub fn power(r: &Rec, below: Option<f64>, above: Option<f64>) -> Result<String> {
    if r.analog.is_empty() {
        return err("Expected voltage_v or current_a data");
    };
    let span = (*r.time.last().unwrap() - r.time[0]) as f64 / 1e9;
    let integrate = |v: &[f64]| {
        v.windows(2)
            .zip(r.time.windows(2))
            .map(|(x, t)| (x[0] + x[1]) * 0.5 * ((t[1] - t[0]) as f64 / 1e9))
            .sum::<f64>()
    };
    let mut s = String::new();
    for (n, v) in r.names.iter().zip(&r.analog) {
        let unit = if n == "voltage_v" { "V" } else { "A" };
        s += &format!(
            "{n}: min {:.6} max {:.6} {unit}",
            v.iter().copied().fold(f64::INFINITY, f64::min),
            v.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        );
        if span > 0. {
            s += &format!(" time-average {:.6} {unit}", integrate(v) / span);
        }
        s.push('\n');
    }
    let index = |k: &str| r.names.iter().position(|s| s == k);
    if let (Some(i), Some(j)) = (index("voltage_v"), index("current_a")) {
        let p: Vec<_> = r.analog[i]
            .iter()
            .zip(&r.analog[j])
            .map(|(v, i)| v * i)
            .collect();
        s += &format!(
            "instantaneous sample power range {:.6}..{:.6} W",
            p.iter().copied().fold(f64::INFINITY, f64::min),
            p.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        );
        if span > 0. {
            let e = integrate(&p);
            s += &format!("; average {:.6} W; energy {e:.6} J", e / span);
        }
        s.push('\n');
    } else {
        s += "Power unavailable: no synchronous voltage/current pair.\n";
    }
    for (limit, low) in [(below, true), (above, false)] {
        if let Some(l) = limit {
            if !l.is_finite() {
                return err("Invalid threshold");
            };
            let v = &r.analog[index("voltage_v").ok_or("No voltage channel")?];
            let hit = |x: f64| if low { x < l } else { x > l };
            let mut count = usize::from(hit(v[0]));
            let mut dt = 0.;
            for (x, t) in v.windows(2).zip(r.time.windows(2)) {
                let (a, b) = (hit(x[0]), hit(x[1]));
                count += usize::from(!a && b);
                let frac = match (a, b) {
                    (true, true) => 1.,
                    (false, false) => 0.,
                    (true, false) => (l - x[0]) / (x[1] - x[0]),
                    (false, true) => (x[1] - l) / (x[1] - x[0]),
                };
                dt += frac * (t[1] - t[0]) as f64 / 1e9;
            }
            s += &format!(
                "{} {l} V: {count} excursion(s), {dt:.9} s; not evidence of a reset.\n",
                if low { "below" } else { "above" }
            );
        }
    }
    Ok(s)
}
