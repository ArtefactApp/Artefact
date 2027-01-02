//! A column's filter: what it keeps, and which rows that leaves.
//!
//! The rules are the ones a spreadsheet user expects from a column's filter
//! menu, and they are all in this file so they can be read and tested without a
//! screen or a workbook:
//!
//! - the search box keeps the rows whose value holds the text, ignoring case;
//! - the checklist keeps the rows whose value is ticked (nothing ticked keeps
//!   nothing, the way Sheets behaves, and no checklist at all keeps every row);
//! - the colours keep the rows whose fill is ticked, blanks included when they
//!   are ticked;
//! - the three are ANDed, as Excel and Sheets do: a row shows when it passes
//!   every part of the criteria that is in use;
//! - a sort reorders the rows it is given: numbers by value, text ignoring
//!   case, blanks last whichever way the sort runs, and equal values keep the
//!   order they came in.
//!
//! Nothing here knows about cells, sheets or painting: a row is a [`Value`].

use std::collections::BTreeSet;

/// What a filter looks at: the value a row shows in the filtered column.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Value {
    /// The cell's text as the sheet shows it.
    pub text: String,
    /// The cell's fill (`0xRRGGBB`), when it has one.
    pub fill: Option<u32>,
}

impl Value {
    pub fn text(text: impl Into<String>) -> Self {
        Self { text: text.into(), fill: None }
    }

    pub fn filled(text: impl Into<String>, fill: u32) -> Self {
        Self { text: text.into(), fill: Some(fill) }
    }

    /// The key the checklist lists this row under: the value as it shows, with
    /// nothing around it, so `"  Cairo "` and `"Cairo"` are one entry.
    pub fn key(&self) -> String {
        self.text.trim().to_string()
    }

    /// The value as the checklist compares it: without the spaces around it and
    /// ignoring case, because a filter cannot tell `Cairo` from `cairo`.
    pub fn folded(&self) -> String {
        fold(&self.text)
    }

    /// Whether the value is a number, which the checklist and the sort put
    /// before text.
    pub fn number(&self) -> Option<f64> {
        let key = self.key();
        if key.is_empty() {
            return None;
        }
        // As a spreadsheet writes them: 5,400, $1,200, 4.0%, 1 234.
        let plain: String = key
            .chars()
            .filter(|c| !matches!(c, ',' | ' ' | '\u{a0}' | '$' | '£' | '€' | '¥' | '%'))
            .collect();
        plain.parse::<f64>().ok().filter(|n| n.is_finite())
    }
}

/// One column's criteria. Each part is off until it is set, so the default
/// keeps every row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Criteria {
    /// The search box: kept when the value holds this text, ignoring case.
    pub text: String,
    /// The checklist: `None` keeps every value, `Some(set)` keeps only the
    /// values in it, and an empty set keeps nothing.
    pub values: Option<BTreeSet<String>>,
    /// The ticked fills. Empty keeps every colour, unless `fills_blank` is set
    /// with it (then only the cells with no fill show).
    pub fills: BTreeSet<u32>,
    /// Whether "no fill" is ticked in the colour list.
    pub fills_blank: bool,
    /// Whether the blank rows are ticked (they are only kept when the checklist
    /// has them ticked, like any other value).
    pub blanks: bool,
}

impl Criteria {
    /// Whether this criteria narrows anything at all.
    pub fn is_on(&self) -> bool {
        !self.text.trim().is_empty()
            || self.values.is_some()
            || !self.fills.is_empty()
            || self.fills_blank
    }

    /// Whether a row with this value passes every part of the criteria.
    pub fn keeps(&self, value: &Value) -> bool {
        if !self.text.trim().is_empty() {
            let needle = self.text.trim().to_lowercase();
            if !value.key().to_lowercase().contains(&needle) {
                return false;
            }
        }
        if let Some(ticked) = &self.values {
            let key = value.folded();
            let keep = if key.is_empty() { self.blanks && ticked.contains(&key) } else { ticked.contains(&key) };
            if !keep {
                return false;
            }
        }
        if !self.fills.is_empty() || self.fills_blank {
            let keep = match value.fill {
                Some(fill) => self.fills.contains(&fill),
                // a cell with no fill is kept when "no fill" is ticked
                None => self.fills_blank,
            };
            if !keep {
                return false;
            }
        }
        true
    }
}

/// A row as the filter sees it, for the row it stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// The row on the sheet (0-based).
    pub row: u32,
    /// Whether the criteria keep it.
    pub kept: bool,
}

/// Which of `values` the criteria keep, row by row.
pub fn kept_rows(values: &[Value], criteria: &Criteria) -> Vec<bool> {
    values.iter().map(|v| criteria.keeps(v)).collect()
}

/// The rows a filter hides: every row the criteria do not keep. With the
/// criteria off, nothing is hidden.
pub fn hidden(values: &[Value], criteria: &Criteria) -> Vec<bool> {
    if !criteria.is_on() {
        return vec![false; values.len()];
    }
    values.iter().map(|v| !criteria.keeps(v)).collect()
}

/// One entry of the checklist: a value, how many rows show it, and whether it
/// is ticked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The value as the column spells it, which is what the list shows.
    pub value: String,
    /// The value as the criteria compare it (folded), which is what ticking it
    /// puts in [`Criteria::values`].
    pub key: String,
    pub count: usize,
    pub ticked: bool,
}

/// The checklist for `values`: every distinct value with how many rows carry
/// it, in the order Excel lists them - numbers by value, then text ignoring
/// case, then blanks at the end - each ticked unless the criteria tick
/// something and leave it out.
///
/// Values that differ only in case are one entry, as they are in Excel, whose
/// AutoFilter cannot be made case sensitive: ticking `Cairo` keeps `cairo` too.
/// The entry shows the first spelling the column used.
pub fn checklist(values: &[Value], criteria: &Criteria) -> Vec<Choice> {
    let mut counts: Vec<(String, String, usize)> = Vec::new();
    for value in values {
        let key = value.folded();
        match counts.iter_mut().find(|(k, _, _)| *k == key) {
            Some((_, _, n)) => *n += 1,
            None => counts.push((key, value.key(), 1)),
        }
    }
    counts.sort_by(|a, b| {
        let (an, bn) = (number(&a.0), number(&b.0));
        match (an, bn) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => {
                let (ae, be) = (a.0.is_empty(), b.0.is_empty());
                match (ae, be) {
                    (true, false) => std::cmp::Ordering::Greater,
                    (false, true) => std::cmp::Ordering::Less,
                    _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()).then_with(|| a.0.cmp(&b.0)),
                }
            }
        }
    });
    counts
        .into_iter()
        .map(|(key, shown, count)| {
            let value = shown;
            let ticked = match &criteria.values {
                None => true,
                Some(set) => {
                    if key.is_empty() {
                        criteria.blanks && set.contains(&key)
                    } else {
                        set.contains(&key)
                    }
                }
            };
            Choice { value, key, count, ticked }
        })
        .collect()
}

/// The colours the checklist offers, with how many rows carry each, the cells
/// with no fill last. A cell's fill is one entry; "no fill" is its own.
pub fn colours(values: &[Value]) -> Vec<(Option<u32>, usize)> {
    let mut out: Vec<(Option<u32>, usize)> = Vec::new();
    for value in values {
        match out.iter_mut().find(|(fill, _)| *fill == value.fill) {
            Some((_, n)) => *n += 1,
            None => out.push((value.fill, 1)),
        }
    }
    out.sort_by(|a, b| match (a.0, b.0) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    out
}

/// How a sort runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Original,
    Ascending,
    Descending,
}

impl Order {
    /// The order a click on the column's sort button gives: ascending, then
    /// descending, then the sheet's own order again.
    pub fn next(self) -> Self {
        match self {
            Self::Original => Self::Ascending,
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Original,
        }
    }
}

/// The rows `values` stand for, in `order`. Blanks go last whichever way the
/// sort runs, as Excel does, and equal values keep the order they came in.
pub fn sorted(values: &[Value], order: Order) -> Vec<usize> {
    let mut rows: Vec<usize> = (0..values.len()).collect();
    if order == Order::Original {
        return rows;
    }
    rows.sort_by(|a, b| {
        let (x, y) = (&values[*a], &values[*b]);
        let (xn, yn) = (x.number(), y.number());
        let (xe, ye) = (x.key().is_empty(), y.key().is_empty());
        // blanks last, whatever the direction
        match (xe, ye) {
            (true, true) => return a.cmp(b),
            (true, false) => return std::cmp::Ordering::Greater,
            (false, true) => return std::cmp::Ordering::Less,
            _ => {}
        }
        let base = match (xn, yn) {
            (Some(xn), Some(yn)) => xn.partial_cmp(&yn).unwrap_or(std::cmp::Ordering::Equal),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => x.key().to_lowercase().cmp(&y.key().to_lowercase()),
        };
        let base = if order == Order::Descending { base.reverse() } else { base };
        base.then_with(|| a.cmp(b))
    });
    rows
}

/// Text as a filter compares it: trimmed, and ignoring case.
pub fn fold(text: &str) -> String {
    text.trim().to_lowercase()
}

/// The filter in use on a sheet: the column it reads and what it keeps. A
/// filter belongs to the column it was opened on; clearing it shows every row
/// again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    pub col: u32,
    pub criteria: Criteria,
}

impl Filter {
    pub fn new(col: u32) -> Self {
        Self { col, criteria: Criteria::default() }
    }

    /// Whether it leaves any row out.
    pub fn is_on(&self) -> bool {
        self.criteria.is_on()
    }
}

fn number(text: &str) -> Option<f64> {
    Value::text(text).number()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(texts: &[&str]) -> Vec<Value> {
        texts.iter().map(|t| Value::text(*t)).collect()
    }

    fn kept(values: &[Value], criteria: &Criteria) -> Vec<usize> {
        hidden(values, criteria)
            .iter()
            .enumerate()
            .filter(|(_, hidden)| !**hidden)
            .map(|(i, _)| i)
            .collect()
    }

    /// The criteria a panel builds from the entries the user ticked.
    fn ticking(values: &[&str]) -> Option<BTreeSet<String>> {
        Some(values.iter().map(|v| fold(v)).collect())
    }

    #[test]
    fn a_filter_that_is_off_hides_nothing() {
        let values = rows(&["Cairo", "", "Alexandria"]);
        assert_eq!(hidden(&values, &Criteria::default()), vec![false, false, false]);
        assert!(!Criteria::default().is_on());
    }

    #[test]
    fn the_search_box_ignores_case_and_matches_inside_the_value() {
        let values = rows(&["Cairo", "cairo west", "Alexandria", "CAIR"]);
        let criteria = Criteria { text: "cAiRo".into(), ..Default::default() };
        assert_eq!(kept(&values, &criteria), vec![0, 1]);
    }

    #[test]
    fn the_search_box_trims_what_was_typed() {
        let values = rows(&["Cairo", "Alexandria"]);
        let criteria = Criteria { text: "  alex  ".into(), ..Default::default() };
        assert_eq!(kept(&values, &criteria), vec![1]);
    }

    #[test]
    fn an_unticked_checklist_keeps_nothing_but_no_checklist_keeps_everything() {
        let values = rows(&["Cairo", "Giza"]);
        let none = Criteria { values: Some(BTreeSet::new()), ..Default::default() };
        assert_eq!(kept(&values, &none), Vec::<usize>::new());
        let all = Criteria::default();
        assert_eq!(kept(&values, &all), vec![0, 1]);
    }

    #[test]
    fn a_ticked_checklist_keeps_only_what_is_ticked() {
        let values = rows(&["Cairo", "Giza", "Cairo", ""]);
        let criteria = Criteria { values: ticking(&["Cairo"]), ..Default::default() };
        assert_eq!(kept(&values, &criteria), vec![0, 2]);
    }

    /// Excel's AutoFilter cannot be made case sensitive, so its list holds one
    /// entry for `Cairo` and `cairo`, and ticking it keeps both.
    #[test]
    fn the_checklist_folds_case_so_ticking_cairo_keeps_cairo() {
        let values = rows(&["Cairo", "cairo", "CAIRO", "Giza"]);
        let list = checklist(&values, &Criteria::default());
        assert_eq!(list.len(), 2, "Cairo and cairo are one entry: {list:?}");
        assert_eq!(list[0].value, "Cairo", "the list shows the first spelling the column used");
        assert_eq!(list[0].count, 3);
        let criteria = Criteria { values: ticking(&[&list[0].value]), ..Default::default() };
        assert_eq!(kept(&values, &criteria), vec![0, 1, 2], "ticking Cairo keeps cairo and CAIRO too");
    }

    #[test]
    fn the_checklist_lists_each_value_once_with_its_count_in_excel_order() {
        let values = rows(&["banana", "Apple", "10", "2", "", "apple"]);
        let list = checklist(&values, &Criteria::default());
        let got: Vec<(String, usize)> = list.iter().map(|c| (c.value.clone(), c.count)).collect();
        assert_eq!(
            got,
            vec![
                ("2".to_string(), 1),
                ("10".to_string(), 1),
                ("Apple".to_string(), 2),
                ("banana".to_string(), 1),
                (String::new(), 1),
            ]
        );
        assert!(list.iter().all(|c| c.ticked));
    }

    #[test]
    fn the_checklist_shows_what_is_ticked() {
        let values = rows(&["Cairo", "Giza"]);
        let criteria = Criteria { values: ticking(&["Giza"]), ..Default::default() };
        let list = checklist(&values, &criteria);
        assert!(!list[0].ticked, "Cairo is not in the criteria, so it is not ticked");
        assert!(list[1].ticked);
    }

    #[test]
    fn a_blank_row_is_kept_only_when_blanks_are_ticked() {
        let values = rows(&["Cairo", "", "  "]);
        let unticked = Criteria { values: ticking(&["Cairo"]), ..Default::default() };
        assert_eq!(kept(&values, &unticked), vec![0]);
        let ticked = Criteria { values: ticking(&["Cairo", ""]), blanks: true, ..Default::default() };
        assert_eq!(kept(&values, &ticked), vec![0, 1, 2]);
    }

    #[test]
    fn the_colours_keep_their_own_fill_and_no_fill_is_its_own_entry() {
        let values =
            vec![Value::filled("Cairo", 0xFFF2CC), Value::text("Giza"), Value::filled("Aswan", 0xFFF2CC)];
        let colours = colours(&values);
        assert_eq!(colours, vec![(Some(0xFFF2CC), 2), (None, 1)]);
        let yellow = Criteria { fills: [0xFFF2CC].into_iter().collect(), ..Default::default() };
        assert_eq!(kept(&values, &yellow), vec![0, 2]);
        let unfilled =
            Criteria { fills: [0xFFF2CC].into_iter().collect(), fills_blank: true, ..Default::default() };
        assert_eq!(kept(&values, &unfilled), vec![0, 1, 2]);
    }

    #[test]
    fn the_parts_of_the_criteria_are_anded() {
        let values = vec![
            Value::filled("Cairo", 0xFFF2CC),
            Value::filled("Cairo west", 0xFFF2CC),
            Value::text("Cairo"),
            Value::filled("Giza", 0xFFF2CC),
        ];
        let criteria = Criteria {
            text: "cairo".into(),
            values: ticking(&["Cairo", "Cairo west"]),
            fills: [0xFFF2CC].into_iter().collect(),
            fills_blank: false,
            blanks: false,
        };
        assert_eq!(kept(&values, &criteria), vec![0, 1]);
    }

    #[test]
    fn a_sort_puts_numbers_by_value_and_text_ignoring_case_and_blanks_last() {
        let values = rows(&["banana", "", "Apple", "10", "2", "apple"]);
        let order = sorted(&values, Order::Ascending);
        let shown: Vec<&str> = order.iter().map(|i| values[*i].text.as_str()).collect();
        assert_eq!(shown, vec!["2", "10", "Apple", "apple", "banana", ""]);
        let down = sorted(&values, Order::Descending);
        let shown: Vec<&str> = down.iter().map(|i| values[*i].text.as_str()).collect();
        assert_eq!(shown, vec!["banana", "Apple", "apple", "10", "2", ""]);
    }

    #[test]
    fn a_sort_keeps_equal_values_in_the_order_they_came_in() {
        let values = rows(&["Cairo", "cairo", "CAIRO"]);
        assert_eq!(sorted(&values, Order::Ascending), vec![0, 1, 2]);
        assert_eq!(sorted(&values, Order::Descending), vec![0, 1, 2]);
        assert_eq!(sorted(&values, Order::Original), vec![0, 1, 2]);
    }

    #[test]
    fn a_number_written_the_way_a_sheet_writes_it_still_sorts_as_a_number() {
        let values = rows(&["5,400", "650", "$1,200", "900"]);
        let shown: Vec<&str> =
            sorted(&values, Order::Ascending).iter().map(|i| values[*i].text.as_str()).collect();
        assert_eq!(shown, vec!["650", "900", "$1,200", "5,400"]);
        assert_eq!(Value::text("5,400").number(), Some(5400.0));
        assert_eq!(Value::text("4.0%").number(), Some(4.0));
        assert_eq!(Value::text("1 234").number(), Some(1234.0));
        assert_eq!(Value::text("Cairo").number(), None);
    }

    #[test]
    fn the_sort_button_cycles_through_its_three_states() {
        assert_eq!(Order::Original.next(), Order::Ascending);
        assert_eq!(Order::Ascending.next(), Order::Descending);
        assert_eq!(Order::Descending.next(), Order::Original);
    }

    #[test]
    fn a_row_is_itself_when_the_criteria_are_off() {
        let values = rows(&["Cairo", "Giza"]);
        assert_eq!(kept_rows(&values, &Criteria::default()), vec![true, true]);
    }
}
