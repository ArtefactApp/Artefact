//! Drawing steps for the mock workbook's charts, as the engine's chart layout
//! gives them: a title, axes, bars, a line or a pie, and a legend, in the
//! chart's own points. The screen paints them with [`super::chart`].

use super::data::{Chart, Prim, Rgba, TextAlign, TextBase};
use super::formula::Value;
use super::mock::{ChartSpec, Kind, MockBook};

/// The colours of the series, in order.
const PALETTE: [u32; 8] = [0x0A84FF, 0x34C759, 0xFF9F0A, 0xAF52DE, 0xFF453A, 0x64D2FF, 0xFFD60A, 0x5E5CE6];

fn rgba(hex: u32, a: f32) -> Rgba {
    [((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, a]
}

fn series_color(i: usize) -> Rgba {
    rgba(PALETTE[i % PALETTE.len()], 1.0)
}

const INK: Rgba = [0.12, 0.14, 0.2, 1.0];
const MUTED: Rgba = [0.42, 0.45, 0.52, 1.0];
const GRID: Rgba = [0.12, 0.14, 0.2, 0.14];

/// A line of text at (x, y): its colour, size and weight, and how it sits on that point.
struct Words {
    color: Rgba,
    size: f32,
    bold: bool,
    align: TextAlign,
    valign: TextBase,
}

fn text(s: impl Into<String>, w: &Words, x: f32, y: f32) -> Prim {
    Prim::Text {
        text: s.into(),
        color: w.color,
        size: w.size,
        bold: w.bold,
        align: w.align,
        valign: w.valign,
        x,
        y,
        rotation: 0.0,
    }
}

/// A round axis maximum above `max`: 1, 2, 2.5, 5 times a power of ten.
fn nice(max: f64) -> f64 {
    if max <= 0.0 {
        return 1.0;
    }
    let p = 10f64.powf(max.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * p).find(|m| *m >= max).unwrap_or(10.0 * p)
}

fn short(n: f64) -> String {
    if n >= 1_000_000.0 {
        format!("{}M", super::formula::general(n / 1_000_000.0))
    } else if n >= 1000.0 {
        format!("{}k", super::formula::general(n / 1000.0))
    } else {
        super::formula::general(n)
    }
}

pub(super) fn build(spec: &ChartSpec, book: &MockBook) -> Chart {
    let (x, y, w, h) = spec.at;
    let cats = book.labels(spec.data, spec.cats);
    let series: Vec<(&str, Vec<f64>)> = spec
        .series
        .iter()
        .map(|(name, span)| {
            let v = book
                .values(spec.data, *span)
                .iter()
                .map(|v| if let Value::Num(n) = v { *n } else { 0.0 })
                .collect();
            (name.as_str(), v)
        })
        .collect();
    let mut prims = vec![
        Prim::Rect {
            x: 0.0,
            y: 0.0,
            w,
            h,
            radius: 10.0,
            fill: Some([1.0, 1.0, 1.0, 1.0]),
            stroke: Some((GRID, 0.75)),
        },
        text(
            &spec.title,
            &Words { color: INK, size: 12.0, bold: true, align: TextAlign::Center, valign: TextBase::Middle },
            w * 0.5,
            17.0,
        ),
    ];
    match spec.kind {
        Kind::Pie => pie(&mut prims, w, h, &cats, series.first().map_or(&[][..], |s| &s.1)),
        Kind::Columns | Kind::Line => plot(&mut prims, spec.kind, w, h, &cats, &series),
    }
    Chart { x, y, width: w, height: h, chart_width: w, chart_height: h, prims }
}

fn plot(prims: &mut Vec<Prim>, kind: Kind, w: f32, h: f32, cats: &[String], series: &[(&str, Vec<f64>)]) {
    let (left, right, top, bottom) = (38.0, w - 14.0, 36.0, h - 46.0);
    let n = cats.len().max(1);
    let max = series.iter().flat_map(|s| s.1.iter().copied()).fold(0.0, f64::max);
    let top_value = nice(max);
    let ticks = 4;
    for t in 0..=ticks {
        let v = top_value * f64::from(t) / f64::from(ticks);
        let yy = bottom - (bottom - top) * t as f32 / ticks as f32;
        prims.push(Prim::Line { pts: vec![[left, yy], [right, yy]], color: GRID, width: 0.6, dash: t > 0 });
        prims.push(text(
            short(v),
            &Words {
                color: MUTED,
                size: 8.0,
                bold: false,
                align: TextAlign::Right,
                valign: TextBase::Middle,
            },
            left - 6.0,
            yy,
        ));
    }
    let group = (right - left) / n as f32;
    let count = series.len().max(1) as f32;
    for (i, label) in cats.iter().enumerate() {
        let cx = left + group * (i as f32 + 0.5);
        prims.push(text(
            label,
            &Words { color: MUTED, size: 8.5, bold: false, align: TextAlign::Center, valign: TextBase::Top },
            cx,
            bottom + 6.0,
        ));
    }
    for (si, (_, values)) in series.iter().enumerate() {
        let color = series_color(si);
        let at = |i: usize, v: f64| {
            (left + group * (i as f32 + 0.5), bottom - (bottom - top) * (v / top_value) as f32)
        };
        match kind {
            Kind::Columns => {
                let bar = group * 0.72 / count;
                for (i, v) in values.iter().enumerate() {
                    let (cx, yy) = at(i, *v);
                    let x0 = cx - group * 0.36 + bar * si as f32;
                    prims.push(Prim::Rect {
                        x: x0,
                        y: yy,
                        w: (bar - 1.5).max(1.0),
                        h: (bottom - yy).max(0.0),
                        radius: 2.0,
                        fill: Some(color),
                        stroke: None,
                    });
                }
            }
            _ => {
                let pts: Vec<[f32; 2]> = values
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let p = at(i, *v);
                        [p.0, p.1]
                    })
                    .collect();
                prims.push(Prim::Line { pts: pts.clone(), color, width: 2.2, dash: false });
                for p in pts {
                    prims.push(Prim::Circle {
                        cx: p[0],
                        cy: p[1],
                        r: 3.2,
                        fill: Some([1.0, 1.0, 1.0, 1.0]),
                        stroke: Some((color, 1.8)),
                    });
                }
            }
        }
    }
    // The legend, centred under the plot.
    if series.len() > 1 {
        let widths: Vec<f32> = series.iter().map(|s| 16.0 + s.0.chars().count() as f32 * 5.0).collect();
        let total: f32 = widths.iter().sum();
        let mut x = (w - total) * 0.5;
        for (i, (name, _)) in series.iter().enumerate() {
            prims.push(Prim::Circle {
                cx: x + 4.0,
                cy: h - 14.0,
                r: 3.5,
                fill: Some(series_color(i)),
                stroke: None,
            });
            prims.push(text(
                *name,
                &Words {
                    color: MUTED,
                    size: 9.0,
                    bold: false,
                    align: TextAlign::Left,
                    valign: TextBase::Middle,
                },
                x + 11.0,
                h - 14.0,
            ));
            x += widths[i];
        }
    }
}

fn pie(prims: &mut Vec<Prim>, w: f32, h: f32, cats: &[String], values: &[f64]) {
    let total: f64 = values.iter().sum();
    if total <= 0.0 {
        return;
    }
    let (cx, cy) = (w * 0.34, (h + 20.0) * 0.5);
    let r = ((h - 52.0) * 0.5).min(w * 0.28);
    let mut a = 0.0f32;
    for (i, v) in values.iter().enumerate() {
        let sweep = (*v / total) as f32 * std::f32::consts::TAU;
        prims.push(Prim::Wedge {
            cx,
            cy,
            r_outer: r,
            r_inner: r * 0.52,
            a0: a,
            a1: a + sweep,
            fill: Some(series_color(i)),
            stroke: Some(([1.0, 1.0, 1.0, 1.0], 1.2)),
        });
        a += sweep;
    }
    prims.push(text(
        short(total),
        &Words { color: INK, size: 13.0, bold: true, align: TextAlign::Center, valign: TextBase::Middle },
        cx,
        cy,
    ));
    // The legend runs down the right side.
    let rows = cats.len().min(10);
    let step = ((h - 56.0) / rows as f32).min(17.0);
    let y0 = (h + 20.0) * 0.5 - step * rows as f32 * 0.5 + step * 0.5;
    for (i, name) in cats.iter().take(rows).enumerate() {
        let yy = y0 + step * i as f32;
        let share = (values.get(i).copied().unwrap_or(0.0) / total * 100.0).round();
        prims.push(Prim::Circle { cx: w * 0.66, cy: yy, r: 3.5, fill: Some(series_color(i)), stroke: None });
        prims.push(text(
            format!("{name} {share}%"),
            &Words { color: MUTED, size: 9.0, bold: false, align: TextAlign::Left, valign: TextBase::Middle },
            w * 0.66 + 9.0,
            yy,
        ));
    }
}
