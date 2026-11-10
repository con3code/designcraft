//! Object › Frame Grid Options: the grid of the selected frame grids' story (Text Frame Options
//! on a frame grid opens it too, as in InDesign).

use serde_json::{Map, Value, json};

use super::{Dialog, text_field, translated_combo};
use crate::DesignApp;
use crate::i18n::tr;
use crate::theme::semibold;

/// The line alignments of a grid (`FrameGrid::line_alignment`), in InDesign's order.
const LINE_ALIGNMENTS: &[(&str, &str)] = &[
    ("leftOrTopAlign", "Align Left"),
    ("centerAlign", "Align Center"),
    ("rightOrBottomAlign", "Align Right"),
    ("leftOrTopJustify", "Justify with Last Line Aligned Left"),
    ("centerJustify", "Justify with Last Line Aligned Center"),
    ("rightOrBottomJustify", "Justify with Last Line Aligned Right"),
    ("fullJustify", "Justify All Lines"),
];

/// Where a line sits in its row (`none`: the lines aren't aligned to the grid).
const GRID_ALIGNMENTS: &[(&str, &str)] = &[
    ("none", "None"),
    ("baseline", "Roman Baseline"),
    ("emTop", "Em Box Top"),
    ("emCenter", "Em Box Center"),
    ("emBottom", "Em Box Bottom"),
    ("icfTop", "ICF Top"),
    ("icfBottom", "ICF Bottom"),
];

/// The width of a number field.
const FIELD: f32 = 70.0;

/// Opens the dialog on the first selected frame grid; says so when none is selected.
pub fn open_frame_grid_options(app: &mut DesignApp) {
    let info = app.session.execute("object.frameGridInfo", &json!({})).ok();
    let Some(grid) = info.as_ref().and_then(|v| v["grids"].get(0)).map(|g| g["grid"].clone()) else {
        app.status(tr(&app.ui.language, "Select a frame grid").to_owned());
        return;
    };
    app.ui.dialog = Some(Dialog::new("frameGridOptions", fields(&grid)));
}

/// The dialog's fields from a grid as `object.frameGridInfo` gives it.
fn fields(grid: &Value) -> Value {
    let pt = |k: &str| grid[k].as_f64().map_or(String::new(), |x| format!("{} pt", (x * 1000.0).round() / 1000.0));
    let pct = |k: &str| grid[k].as_f64().map_or_else(|| "100".to_owned(), |x| format!("{}", (x * 1000.0).round() / 10.0));
    let s = |k: &str| grid[k].as_str().unwrap_or_default().to_owned();
    json!({
        "font": s("font"), "fontStyle": s("fontStyle"), "size": pt("size"), "vScale": pct("vScale"), "hScale": pct("hScale"),
        "charAki": pt("charAki"), "lineAki": pt("lineAki"), "lineAlignment": s("lineAlignment"),
        "gridAlignment": grid["gridAlignment"].as_str().unwrap_or("none"), "characterAlignment": s("characterAlignment"),
    })
}

pub(super) fn body(app: &DesignApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let lang = app.ui.language.clone();
    crate::rtl::label(ui, egui::RichText::new(tr(&lang, "Grid Attributes")).font(semibold(12.0)));
    ui.horizontal(|ui| {
        crate::rtl::label(ui, tr(&lang, "Font:"));
        text_field(ui, d, "font", 140.0);
        crate::rtl::label(ui, tr(&lang, "Font Style:"));
        text_field(ui, d, "fontStyle", 80.0);
    });
    // A grid column is no wider than it was the frame before, so a column of fields alone never
    // grows to the width they ask for: without a minimum these showed two characters.
    egui::Grid::new("fgo_attrs").num_columns(4).spacing([8.0, 6.0]).min_col_width(FIELD).show(ui, |ui| {
        crate::rtl::label(ui, tr(&lang, "Size:"));
        text_field(ui, d, "size", FIELD);
        ui.end_row();
        crate::rtl::label(ui, tr(&lang, "Vertical:"));
        text_field(ui, d, "vScale", FIELD);
        crate::rtl::label(ui, tr(&lang, "Horizontal:"));
        text_field(ui, d, "hScale", FIELD);
        ui.end_row();
        crate::rtl::label(ui, tr(&lang, "Character Aki:"));
        text_field(ui, d, "charAki", FIELD);
        crate::rtl::label(ui, tr(&lang, "Line Aki:"));
        text_field(ui, d, "lineAki", FIELD);
        ui.end_row();
    });
    ui.add_space(6.0);
    crate::rtl::label(ui, egui::RichText::new(tr(&lang, "Alignment Options")).font(semibold(12.0)));
    egui::Grid::new("fgo_align").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        crate::rtl::label(ui, tr(&lang, "Line Alignment:"));
        translated_combo(&lang, ui, d, "lineAlignment", LINE_ALIGNMENTS);
        ui.end_row();
        crate::rtl::label(ui, tr(&lang, "Grid Alignment:"));
        translated_combo(&lang, ui, d, "gridAlignment", GRID_ALIGNMENTS);
        ui.end_row();
        crate::rtl::label(ui, tr(&lang, "Character Alignment:"));
        // A character is always somewhere in its cell: no None.
        translated_combo(&lang, ui, d, "characterAlignment", GRID_ALIGNMENTS.get(1..).unwrap_or_default());
        ui.end_row();
    });
}

/// The parameters of `object.frameGridOptions` from the dialog: fields that don't read as a
/// number are left out (the grid keeps its value), and the engine brings the rest into range.
pub(super) fn params(d: &Dialog) -> Value {
    let mut p = Map::new();
    for k in ["font", "fontStyle"] {
        let v = d.s(k);
        p.insert(k.into(), if v.trim().is_empty() { Value::Null } else { json!(v.trim()) });
    }
    for k in ["lineAlignment", "gridAlignment", "characterAlignment"] {
        let v = d.s(k);
        if !v.is_empty() {
            p.insert(k.into(), json!(v));
        }
    }
    for k in ["size", "charAki", "lineAki"] {
        if let Some(v) = d.pt(k).filter(|v| v.is_finite()) {
            p.insert(k.into(), json!(v));
        }
    }
    for k in ["vScale", "hScale"] {
        if let Some(v) = d.n(k).filter(|v| v.is_finite()) {
            p.insert(k.into(), json!(v / 100.0));
        }
    }
    Value::Object(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every field shows its value: the number fields in the grid's columns are as wide as they
    /// ask, where they showed two characters (`100` read `10`).
    #[test]
    fn the_fields_are_wide_enough_for_their_values() {
        use egui_kittest::{Harness, kittest::Queryable};
        let grid = json!({"size": 9.213, "hScale": 0.875, "vScale": 1.125, "charAki": 1.5, "lineAki": 6.75, "font": "Source Serif 4",
            "fontStyle": "Regular", "lineAlignment": "leftOrTopJustify", "gridAlignment": "emCenter", "characterAlignment": "emCenter"});
        let app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        let mut h = Harness::builder()
            .with_context_setup(|ctx| {
                crate::theme::install_fonts(ctx, "");
            })
            .with_accessibility_check(false)
            .with_size(egui::vec2(700.0, 500.0))
            .build_ui_state(
                |ui, state: &mut (DesignApp, Dialog)| body(&state.0, ui, &mut state.1),
                (app, Dialog::new("frameGridOptions", fields(&grid))),
            );
        h.run_steps(4);
        for value in ["9.213 pt", "112.5", "87.5", "1.5 pt", "6.75 pt"] {
            // The field and the text inside it both carry the value; the field is the wider.
            let w = h.query_all_by_value(value).map(|n| n.rect().width()).fold(0.0, f32::max);
            assert!(w >= FIELD - 1.0, "{value}: {w} wide");
        }
    }

    #[test]
    fn the_fields_go_back_as_the_grid_they_came_from() {
        let grid = json!({"size": 9.213, "hScale": 0.9, "vScale": 1.0, "charAki": 0.0, "lineAki": 6.9, "font": "Source Serif 4", "fontStyle": null,
            "lineAlignment": "centerJustify", "gridAlignment": null, "characterAlignment": "icfBottom"});
        let d = Dialog::new("frameGridOptions", fields(&grid));
        assert_eq!(d.s("gridAlignment"), "none", "a grid without grid alignment shows None");
        let p = params(&d);
        assert_eq!(p["size"], json!(9.213));
        assert!((p["hScale"].as_f64().unwrap() - 0.9).abs() < 1e-9);
        assert_eq!((p["font"].clone(), p["fontStyle"].clone()), (json!("Source Serif 4"), Value::Null));
        assert_eq!((p["lineAlignment"].clone(), p["gridAlignment"].clone()), (json!("centerJustify"), json!("none")));
        // A field that isn't a number is left out.
        let mut d = d;
        d.fields.insert("size".into(), json!("large"));
        assert!(params(&d).get("size").is_none());
    }
}
