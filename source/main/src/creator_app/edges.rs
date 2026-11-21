//! Panel edges the mouse drags: the sidebar's right edge, the right dock's
//! left edge and the line between the Explorer and the Properties, the
//! Output's top, the line between a step page's rows and its preview, and
//! the asset Explorer's list edge. Each size is kept in the store when the
//! button comes up, so the window opens the same next time.
use super::theme::{self, Ctx};
use super::{
    Edge, Kit, Layout, Mouse, Place, Rect, TOP_H, Tool, flow, side_w, sizes, status_y, tools,
};

/// How far either side of an edge the mouse takes it.
const REACH: f32 = 4.;

/// An edge's line: vertical (x, top, bottom) or horizontal (y, left,
/// right).
#[derive(Clone, Copy)]
struct Line {
    across: bool,
    at: f32,
    from: f32,
    to: f32,
}

fn lines(k: &Kit) -> Vec<(Edge, Line)> {
    let mut out = Vec::new();
    if k.place == Place::Setup {
        return out;
    }
    let bottom = status_y();
    out.push((
        Edge::Side,
        Line {
            across: false,
            at: side_w(),
            from: TOP_H,
            to: bottom,
        },
    ));
    let l = Layout::of(k);
    let dock = l.explorer.or(l.props);
    if let Some(r) = dock {
        out.push((
            Edge::Dock,
            Line {
                across: false,
                at: r[0],
                from: TOP_H,
                to: bottom,
            },
        ));
    }
    if let (Some(_), Some(p)) = (l.explorer, l.props) {
        out.push((
            Edge::DockSplit,
            Line {
                across: true,
                at: p[1],
                from: p[0],
                to: p[0] + p[2],
            },
        ));
    }
    if let Some(o) = l.output {
        out.push((
            Edge::Output,
            Line {
                across: true,
                at: o[1],
                from: o[0],
                to: o[0] + o[2],
            },
        ));
    }
    if k.place == Place::Studio
        && k.tool == Tool::Project
        && k.flow.is_some()
        && !flow::stacked(k)
        && let Some(r) = flow::preview_rect(k)
    {
        out.push((
            Edge::Preview,
            Line {
                across: false,
                at: r[0] - flow::PREVIEW_GAP / 2.,
                from: r[1],
                to: r[1] + r[3],
            },
        ));
    }
    if k.place == Place::Studio && k.tool == Tool::Assets {
        let (x, w, _, _) = tools::list_geometry(k);
        out.push((
            Edge::AssetList,
            Line {
                across: false,
                at: x + w,
                from: l.center[1],
                to: l.center[1] + l.center[3],
            },
        ));
    }
    out
}

/// The edge under the point, if any (the last drawn wins).
pub fn under(k: &Kit, at: [f32; 2]) -> Option<Edge> {
    lines(k)
        .into_iter()
        .rev()
        .find(|(_, l)| {
            let (along, off) = if l.across {
                (at[0], at[1])
            } else {
                (at[1], at[0])
            };
            (off - l.at).abs() <= REACH && along >= l.from && along <= l.to
        })
        .map(|(e, _)| e)
}

/// Whether the edge runs left to right (dragged up and down).
pub fn across(edge: Edge) -> bool {
    matches!(edge, Edge::DockSplit | Edge::Output)
}

/// The mouse on the edges: a press on one starts a drag, which moves it
/// until the button comes up. True when the mouse was the edge's.
pub fn pointer(k: &mut Kit, m: Mouse) -> bool {
    let Some(at) = m.at else {
        return k.resizing.is_some();
    };
    if k.resizing.is_none() && m.pressed {
        k.resizing = under(k, at);
    }
    let Some(edge) = k.resizing else {
        return false;
    };
    let s = &mut k.store;
    let px = |v: f32| v.round().max(0.) as u32;
    match edge {
        Edge::Side => s.side_w = px(at[0]),
        Edge::Dock => s.dock_w = px(theme::cw() - at[0]),
        Edge::DockSplit => {
            let full = (status_y() - TOP_H).max(1.);
            s.dock_split = px((at[1] - TOP_H) / full * 100.).clamp(15, 85);
        }
        Edge::Output => s.output_h = px(status_y() - at[1]),
        Edge::Preview => {
            if let Some(share) = flow::preview_share_at(k, at[0]) {
                k.store.preview_share = share;
            }
        }
        Edge::AssetList => {
            let (x, _, _, _) = tools::list_geometry(k);
            k.store.assets_list_w = px(at[0] - x).max(1);
        }
    }
    sizes::set(&k.store);
    if !m.down {
        k.resizing = None;
        let _ = k.store.save(&k.state_dir);
    }
    true
}

/// The edge under the mouse (or being dragged) drawn in the accent.
pub fn draw(k: &Kit, c: &mut Ctx) {
    let Some(edge) = k.resizing.or_else(|| c.mouse.and_then(|at| under(k, at))) else {
        return;
    };
    let Some((_, l)) = lines(k).into_iter().find(|(e, _)| *e == edge) else {
        return;
    };
    let r: Rect = if l.across {
        [l.from, l.at - 1., l.to - l.from, 2.]
    } else {
        [l.at - 1., l.from, 2., l.to - l.from]
    };
    c.fill(r, theme::ACCENT, 1.);
}
