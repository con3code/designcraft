//! Frame grids: grid-aligned paragraphs set their lines on the grid's rows, as InDesign does
//! (measured with 12 pt cells and a 6 pt line aki: rows 18 pt apart, 12 pt high).

use designcraft_doc::FrameGrid;
use designcraft_doc::cjk::CharacterAlignment as R;

use super::*;

const EPS: f64 = 1e-6;

/// Composed lines of `text` in a frame grid story of 12 pt cells and 6 pt line aki, after `edit`;
/// with the frame's rows.
fn grid_lines(text: &str, para: ParaAttrs, edit: impl FnOnce(&mut Document, StoryId)) -> (Vec<Line>, FrameRows) {
    grid_lines_from(0.0, text, para, edit)
}

/// [`grid_lines`] with the first baseline `first` below the frame top (a fixed offset, so the
/// test font's ascent doesn't move it).
fn grid_lines_from(first: f64, text: &str, para: ParaAttrs, edit: impl FnOnce(&mut Document, StoryId)) -> (Vec<Line>, FrameRows) {
    grid_lines_with(designcraft_doc::FirstBaseline::Fixed, first, text, para, edit)
}

/// [`grid_lines`] with the frame's first baseline offset `fb` and its minimum `min`.
fn grid_lines_with(
    fb: designcraft_doc::FirstBaseline,
    min: f64,
    text: &str,
    para: ParaAttrs,
    edit: impl FnOnce(&mut Document, StoryId),
) -> (Vec<Line>, FrameRows) {
    let (mut d, sid, fid) = doc_with(text, Rect::new(0.0, 0.0, 300.0, 400.0), para);
    d.story_mut(sid).unwrap().frame_grid = Some(FrameGrid { size: 12.0, line_aki: 6.0, ..Default::default() });
    if let Some(tf) = d.item_mut(fid).and_then(|i| i.text_frame_mut()) {
        tf.options.first_baseline = fb;
        tf.options.first_baseline_min = min;
    }
    edit(&mut d, sid);
    let rows = frame_specs(&d, sid)[0].frame_grid.expect("a frame grid frame has rows");
    let cs = compose_story(&d, sid, &ComposeOptions::default());
    (all_lines(&cs).into_iter().cloned().collect(), rows)
}

fn aligned(r: R) -> ParaAttrs {
    ParaAttrs { grid_align: Some(GridAlign::AllLines), grid_reference: Some(r), ..Default::default() }
}

/// A line's em box (top, bottom), y down, as the composer measures it for grid alignment: its
/// largest glyph's em, split by the face's ascent and descent.
fn em_box(l: &Line) -> (f64, f64) {
    let g = l.glyphs.iter().max_by(|a, b| a.sy.abs().total_cmp(&b.sy.abs())).unwrap();
    let (a, b) = g.face.vertical_metrics();
    let em = g.face.units_per_em() * g.sy.abs();
    let base = l.baseline + g.y;
    (base - em * a / (a + b), base + em * b / (a + b))
}

fn em_centre_of(l: &Line) -> f64 {
    let (t, b) = em_box(l);
    (t + b) / 2.0
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < EPS
}

#[test]
fn a_paragraphs_grid_alignment_puts_its_lines_on_the_rows() {
    for (r, at) in [(R::EmTop, 0.0), (R::EmCenter, 6.0), (R::EmBottom, 12.0)] {
        let (lines, rows) = grid_lines("AB\nCD\nEF", aligned(r), |_, _| {});
        assert_eq!(lines.len(), 3);
        let y: Vec<f64> = lines
            .iter()
            .map(|l| {
                let (t, b) = em_box(l);
                match r {
                    R::EmTop => t,
                    R::EmCenter => (t + b) / 2.0,
                    _ => b,
                }
            })
            .collect();
        // Each line on a row, one row after the other: the rows are farther apart than the leading.
        for (k, w) in y.windows(2).enumerate() {
            assert!(close(w[1] - w[0], rows.pitch), "{r:?} line {k}: {y:?}");
        }
        assert!(close(y[0], rows.top + at), "{r:?} on the first row's {at}: {y:?}");
    }
}

#[test]
fn the_first_line_is_on_the_first_row_with_an_ascent_first_baseline() {
    // InDesign: Ascent, Em Box Height and a 0 fixed offset all put a 12 pt line on the first row,
    // even in a face whose ascender reaches above its em box; Leading puts it on the second.
    for (fb, row) in [
        (designcraft_doc::FirstBaseline::Ascent, 0.0),
        (designcraft_doc::FirstBaseline::EmboxHeight, 0.0),
        (designcraft_doc::FirstBaseline::Leading, 1.0),
    ] {
        let (lines, rows) = grid_lines_with(fb, 0.0, "漢字", aligned(R::EmCenter), |_, _| {});
        let want = rows.top + row * rows.pitch + rows.cell / 2.0;
        assert!(close(em_centre_of(&lines[0]), want), "{fb:?}: {} not {want}", em_centre_of(&lines[0]));
    }
}

/// Lines of a `size` pt heading and a 12 pt body aligned by `r`, the heading's em box top on the
/// frame top before the grid moves it (InDesign's Em Box Height first baseline in a frame grid).
fn heading(size: f64, r: R) -> (Vec<Line>, FrameRows) {
    heading_in(false, size, r)
}

/// [`heading`] in a horizontal or a vertical story.
fn heading_in(vertical: bool, size: f64, r: R) -> (Vec<Line>, FrameRows) {
    let big = move |d: &mut Document, sid: StoryId| {
        let st = d.story_mut(sid).unwrap();
        st.vertical = vertical;
        st.format_chars(0..4, |f| f.over.size = Some(size));
    };
    let (probe, _) = grid_lines_from(0.0, "Head\nBody", ParaAttrs::default(), big);
    let above = probe[0].baseline - em_box(&probe[0]).0;
    grid_lines_from(above, "Head\nBody", aligned(r), big)
}

#[test]
fn a_heading_larger_than_a_cell_takes_the_first_rows_its_em_box_needs() {
    // 20 pt in 12 pt cells: rows 0–1 (0..30), centred at 15, though its natural em centre (10) is
    // below the first row's (6); the body goes on row 2 (centre 42).
    let (lines, rows) = heading(20.0, R::EmCenter);
    let (head, body) = (em_centre_of(&lines[0]), em_centre_of(&lines[1]));
    assert!(close(head, rows.top + 15.0), "{head}");
    assert!(close(body, rows.top + 2.0 * rows.pitch + 6.0), "{body}");
    // 40 pt: three rows (0..48), centred at 24.
    let (lines, rows) = heading(40.0, R::EmCenter);
    assert!(close(em_centre_of(&lines[0]), rows.top + 24.0), "{}", em_centre_of(&lines[0]));
    assert!(close(em_centre_of(&lines[1]), rows.top + 3.0 * rows.pitch + 6.0));
    // Em box bottom: a 30 pt heading's bottom on the second row's bottom (30), where it already is.
    let (lines, rows) = heading(30.0, R::EmBottom);
    assert!(close(em_box(&lines[0]).1, rows.top + rows.pitch + rows.cell), "{:?}", em_box(&lines[0]));
}

#[test]
fn icf_alignment_puts_the_em_box_edge_on_the_cells_icf_whatever_the_size() {
    // InDesign: 6 to 30 pt text with ICF Top all start the same way into a 12 pt cell.
    let top = |size: f64| {
        let (lines, rows) = heading(size, R::IcfTop);
        em_box(&lines[0]).0 - rows.top
    };
    let (small, large) = (top(8.0), top(20.0));
    assert!(close(small, large), "{small} {large}");
    assert!(small > 0.0 && small < 0.5 * 12.0, "inside the cell: {small}");
    // ICF Bottom: the em box bottom as far above the cell's bottom as ICF Top is below its top.
    let (lines, rows) = heading(8.0, R::IcfBottom);
    let below = rows.top + rows.cell - em_box(&lines[0]).1;
    assert!(close(below, small), "{below} {small}");
}

#[test]
fn roman_baseline_alignment_puts_the_baseline_on_the_last_rows_baseline() {
    // A 20 pt line takes rows 0–1; its baseline goes where a cell-sized em box on row 1 has its own.
    let (lines, rows) = heading(20.0, R::Baseline);
    let (top, bottom) = em_box(&lines[0]);
    let roman = (lines[0].baseline - top) / (bottom - top);
    assert!(close(lines[0].baseline, rows.top + rows.pitch + roman * rows.cell), "{} {roman}", lines[0].baseline);
}

#[test]
fn gyoudori_given_is_used_as_given() {
    // Three rows for a 12 pt line: centred on the middle row; one row for a 20 pt line, even though
    // its em box overflows it.
    let (lines, rows) = grid_lines("Head\nBody", aligned(R::EmCenter), |d, sid| {
        d.story_mut(sid).unwrap().format_paras(0..4, |p| p.para.grid_gyoudori = Some(3));
    });
    assert!(close(em_centre_of(&lines[0]), rows.top + rows.pitch + 6.0));
    assert!(close(em_centre_of(&lines[1]), rows.top + 3.0 * rows.pitch + 6.0));
    let (lines, rows) = grid_lines("Head\nBody", aligned(R::EmCenter), |d, sid| {
        let st = d.story_mut(sid).unwrap();
        st.format_chars(0..4, |f| f.over.size = Some(20.0));
        st.format_paras(0..4, |p| p.para.grid_gyoudori = Some(1));
    });
    assert!(close(em_centre_of(&lines[0]), rows.top + 6.0));
    assert!(close(em_centre_of(&lines[1]), rows.top + rows.pitch + 6.0));
}

#[test]
fn space_before_moves_a_line_to_the_next_row_it_reaches() {
    // Space before 20 takes the next line past row 1 to row 2; 5 keeps it on row 1.
    for (space, row) in [(5.0, 1.0), (20.0, 2.0)] {
        let (lines, rows) = grid_lines("AB\nCD", aligned(R::EmTop), |d, sid| {
            let st = d.story_mut(sid).unwrap();
            // Leading as solid as the cell, as Apply Grid Format leaves it (100 % auto leading).
            st.format_chars(0..5, |f| f.over.leading = Some(designcraft_doc::Leading::Points(12.0)));
            st.format_paras(3..5, |p| p.para.space_before = Some(space));
        });
        assert!(close(em_box(&lines[1]).0, rows.top + row * rows.pitch), "{space}: {:?}", em_box(&lines[1]));
    }
}

#[test]
fn paragraphs_not_aligned_to_the_grid_follow_their_leading() {
    let (lines, rows) = grid_lines("AB\nCD", ParaAttrs::default(), |_, _| {});
    let step = lines[1].baseline - lines[0].baseline;
    assert!(!close(step, rows.pitch), "no snapping: {step}");
}

#[test]
fn a_frame_grid_replaces_the_baseline_grid() {
    let (lines, rows) = grid_lines("AB\nCD", aligned(R::Baseline), |d, sid| {
        d.settings.baseline_grid.start = 3.0;
        d.settings.baseline_grid.increment = 10.0;
        let fid = d.story(sid).unwrap().frames[0];
        if let Some(tf) = d.item_mut(fid).and_then(|i| i.text_frame_mut()) {
            tf.options.baseline_grid = Some(designcraft_doc::FrameBaselineGrid::new(0.0, 10.0));
        }
    });
    // On the rows (18 apart), not on the 10 pt baseline grids.
    assert!(close(lines[1].baseline - lines[0].baseline, rows.pitch), "{} {}", lines[0].baseline, lines[1].baseline);
}

#[test]
fn hostile_grids_compose_without_panicking() {
    for g in [
        FrameGrid { size: f64::NAN, line_aki: f64::INFINITY, ..Default::default() },
        FrameGrid { size: 0.0, line_aki: -1e9, v_scale: 0.0, ..Default::default() },
        FrameGrid { size: 1e12, h_scale: f64::NEG_INFINITY, ..Default::default() },
    ] {
        let (mut d, sid, _) = doc_with("AB\nCD", Rect::new(0.0, 0.0, 300.0, 400.0), aligned(R::EmCenter));
        d.story_mut(sid).unwrap().frame_grid = Some(g);
        let rows = frame_specs(&d, sid)[0].frame_grid.unwrap();
        assert!(rows.pitch > 0.0 && rows.cell > 0.0, "{rows:?}");
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        assert!(all_lines(&cs).iter().all(|l| l.baseline.is_finite()));
    }
}

/// Vertical frame grids: the same rules in the turned box the composer sets vertical text in,
/// where the frame's right edge is the top and rows follow leftwards.
mod vertical {
    use super::*;

    fn upright(d: &mut Document, sid: StoryId) {
        d.story_mut(sid).unwrap().vertical = true;
    }

    #[test]
    fn rows_start_at_the_right_edge_and_are_as_wide_as_a_cell_across() {
        let (mut d, sid, _) = doc_with("AB", Rect::new(0.0, 0.0, 300.0, 400.0), aligned(R::EmCenter));
        // 10 pt cells at 80 % wide and 120 % high: horizontal rows are 12 high, vertical ones 8 wide.
        d.story_mut(sid).unwrap().frame_grid = Some(FrameGrid { size: 10.0, h_scale: 0.8, v_scale: 1.2, line_aki: 6.0, ..Default::default() });
        let across = |d: &Document| frame_specs(d, sid)[0].frame_grid.map(|r| (r.top, r.cell, r.pitch));
        assert_eq!(across(&d), Some((0.0, 12.0, 18.0)));
        upright(&mut d, sid);
        // The turned box starts at the frame's right edge (its top); the text area here has no inset.
        assert_eq!(across(&d), Some((0.0, 8.0, 14.0)));
        assert!(frame_specs(&d, sid)[0].grid.is_none(), "no baseline grid in a frame grid");
    }

    #[test]
    fn lines_go_on_the_rows_as_in_horizontal_text() {
        for r in [R::EmTop, R::EmCenter, R::EmBottom, R::IcfTop, R::IcfBottom, R::Baseline] {
            let (across, _) = grid_lines("AB\nCD\nEF", aligned(r), |_, _| {});
            let (down, rows) = grid_lines("AB\nCD\nEF", aligned(r), upright);
            assert_eq!(down.len(), 3);
            let boxes = |ls: &[Line]| ls.iter().map(em_box).collect::<Vec<_>>();
            let (a, b) = (boxes(&across), boxes(&down));
            for (k, (h, v)) in a.iter().zip(&b).enumerate() {
                assert!(close(h.0, v.0) && close(h.1, v.1), "{r:?} line {k}: {a:?} {b:?}");
            }
            assert!(close(b[1].0 - b[0].0, rows.pitch), "{r:?}: {b:?}");
        }
    }

    #[test]
    fn a_heading_takes_the_rows_from_the_right_as_indesign_sets_it() {
        // InDesign, 20 pt in 12 pt cells with a 6 pt line aki, from the frame's right edge:
        // Em Box Center 5..25, Em Box Top 0..20, Em Box Bottom 10..30.
        for (r, from) in [(R::EmCenter, 5.0), (R::EmTop, 0.0), (R::EmBottom, 10.0)] {
            let (lines, rows) = heading_in(true, 20.0, r);
            let (right, left) = em_box(&lines[0]);
            assert!(close(right, rows.top + from) && close(left, rows.top + from + 20.0), "{r:?}: {right}..{left}");
        }
        // Roman baseline: on the second row's roman baseline, as in horizontal text.
        let (lines, rows) = heading_in(true, 20.0, R::Baseline);
        let (top, bottom) = em_box(&lines[0]);
        let roman = (lines[0].baseline - top) / (bottom - top);
        assert!(close(lines[0].baseline, rows.top + rows.pitch + roman * rows.cell), "{}", lines[0].baseline);
    }
}

/// Grid tracking (InDesign, observed black-box with 12 pt cells and a 2 pt character aki): each
/// full-width character's em grows by the aki, so 12 pt text advances 14 and lands on the cells;
/// Latin keeps its width, and the mojikumi aki grows with the em.
mod grid_tracking {
    use super::*;

    const FAMILY: &str = "Grid Tracking Test";

    /// The glyphs of one-line `text` at 12 pt in a frame `width` wide: a frame grid of 12 pt cells
    /// and a 2 pt aki when `grid`, with grid tracking `on` and the paragraph's mojikumi `set`.
    fn line(text: &str, width: f64, grid: bool, on: bool, set: &str, vertical: bool) -> Vec<Vec<PlacedGlyph>> {
        let font = designcraft_fonts::testing::font_mapping(FAMILY, &[('漢', '‰'), ('字', '‰'), ('（', '‰'), ('A', 'A')]).unwrap();
        designcraft_fonts::FontDb::global().add_font(font);
        let para = ParaAttrs { cjk_grid_tracking: Some(on), ..Default::default() };
        let (mut d, sid, _) = doc_with(text, Rect::new(0.0, 0.0, width, 400.0), para);
        let st = d.story_mut(sid).unwrap();
        st.vertical = vertical;
        st.frame_grid = grid.then(|| FrameGrid { size: 12.0, char_aki: 2.0, ..Default::default() });
        st.paras[0].para.mojikumi = Some(set.into());
        st.format_chars(0..text.len(), |f| {
            f.over.font_family = Some(FAMILY.into());
            f.over.size = Some(12.0);
        });
        let cs = compose_story(&d, sid, &ComposeOptions::default());
        all_lines(&cs).iter().map(|l| l.glyphs.clone()).collect()
    }

    fn xs(glyphs: &[PlacedGlyph]) -> Vec<f64> {
        glyphs.iter().filter(|g| g.adv > 0.0).map(|g| g.x).collect()
    }

    fn advance(glyphs: &[PlacedGlyph], c: char) -> f64 {
        glyphs.iter().find(|g| g.rendered_char == c).map(|g| g.adv).unwrap()
    }

    #[test]
    fn full_width_characters_advance_by_the_cell_and_start_on_the_first() {
        for vertical in [false, true] {
            let on = line("漢字漢字", 300.0, true, true, "Nothing", vertical);
            let off = line("漢字漢字", 300.0, true, false, "Nothing", vertical);
            let (on, off) = (xs(&on[0]), xs(&off[0]));
            let em = off[1] - off[0];
            assert!(close(on[0], off[0]), "the first glyph stays on the line start: {on:?} {off:?}");
            for w in on.windows(2) {
                assert!(close(w[1] - w[0], em + 2.0 * em / 12.0), "vertical {vertical}: {on:?}");
            }
        }
    }

    #[test]
    fn only_a_frame_grid_tracks() {
        let plain = line("漢字漢字", 300.0, false, true, "Nothing", false);
        let off = line("漢字漢字", 300.0, true, false, "Nothing", false);
        assert_eq!(xs(&plain[0]), xs(&off[0]));
    }

    #[test]
    fn latin_keeps_its_width_and_the_mojikumi_aki_grows_with_the_em() {
        // Kana–Latin aki: 3 pt at 12 pt, 3.5 pt with a 2 pt grid aki (InDesign).
        let set = "LineEndAllOneHalfEmEnum";
        let on = &line("漢A漢", 300.0, true, true, set, false)[0];
        let off = &line("漢A漢", 300.0, true, false, set, false)[0];
        assert!(close(advance(on, 'A'), advance(off, 'A')), "Latin keeps its width");
        // The kanji before the Latin: grown by the aki's share of its width, less the half it gives
        // back at the line start, plus the grown kana–Latin aki.
        let (glyph, em) = (advance(&line("漢", 300.0, true, false, set, false)[0], '漢'), 12.0);
        let aki = advance(off, '漢') - glyph;
        let grown = glyph * 14.0 / 12.0 - glyph * 2.0 / em / 2.0 + aki * 14.0 / 12.0;
        assert!(close(advance(on, '漢'), grown), "{} {grown}", advance(on, '漢'));
        // A half-width opening bracket at the line start grows by half the aki.
        let on = &line("（漢", 300.0, true, true, set, false)[0];
        let off = &line("（漢", 300.0, true, false, set, false)[0];
        assert!(advance(off, '（') < 0.75 * advance(off, '漢'), "the set halves it at the line start");
        // Grown with the em, less half of its own growth given back at the line start.
        let (half, grown) = (advance(off, '（'), advance(off, '（') * 14.0 / 12.0);
        assert!(close(advance(on, '（'), grown - (grown - half) / 2.0), "{} {half}", advance(on, '（'));
    }

    #[test]
    fn a_frame_as_wide_as_its_cells_holds_that_many_characters() {
        let em = {
            let off = line("漢字", 300.0, true, false, "Nothing", false);
            xs(&off[0])[1] - xs(&off[0])[0]
        };
        let pitch = em + 2.0 * em / 12.0;
        // Five cells and the four aki between them: seven characters set five on the first line.
        // (The break is inside the paragraph: at its end the last line's give-back needs #2501.)
        let width = 5.0 * pitch - 2.0 * em / 12.0;
        let lines = line("漢字漢字漢字漢", width, true, true, "Nothing", false);
        assert_eq!(lines.iter().map(Vec::len).collect::<Vec<_>>(), [5, 2]);
    }
}
