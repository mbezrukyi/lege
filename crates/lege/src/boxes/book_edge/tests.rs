use gpui::{Bounds, Pixels, Point, point, px, size};
use session::BookEdge;
use session::book_edge::Piece;

use super::{Outline, piece_spans};

const POSITION_BOX: Bounds<Pixels> = Bounds {
    origin: point(px(0.0), px(0.0)),
    size: size(px(420.0), px(170.0)),
};
const REM_SIZE: Pixels = px(1.0);
const TOP_GAP: Pixels = px(10.0);
const CENTRE_INSET: f32 = 11.5;
const TOLERANCE: f32 = 0.01;

fn assert_near(drawn: Point<Pixels>, expected: (f32, f32)) {
    let (x, y) = (f32::from(drawn.x), f32::from(drawn.y));
    assert!(
        (x - expected.0).abs() < TOLERANCE && (y - expected.1).abs() < TOLERANCE,
        "the point is at {x}, {y} and not at {}, {}",
        expected.0,
        expected.1
    );
}

fn equal_pieces(count: usize) -> BookEdge {
    BookEdge {
        pieces: vec![
            Piece {
                book_share: 1.0 / count as f32,
                read_share: 0.0,
                is_selected: false,
            };
            count
        ],
        marks: Vec::new(),
    }
}

fn gap_between_first_pieces(piece_count: usize, edge_length: Pixels) -> f32 {
    let spans = piece_spans(&equal_pieces(piece_count), edge_length, REM_SIZE);
    f32::from(spans[1].start - spans[0].end)
}

#[test]
fn position_box_edge_is_as_long_as_in_trial_version() {
    let outline = Outline::around(POSITION_BOX, REM_SIZE);
    let edge_length = f32::from(outline.edge_length(REM_SIZE));
    assert!((edge_length - 1047.1).abs() < 0.1, "{edge_length}");
}

#[test]
fn edge_runs_clockwise_from_top_middle_with_gap_between_its_ends() {
    let outline = Outline::around(POSITION_BOX, REM_SIZE);
    let half_gap = f32::from(TOP_GAP) / 2.0;
    let length = f32::from(outline.length());
    assert_near(
        outline.point_at(TOP_GAP / 2.0),
        (210.0 + half_gap, CENTRE_INSET),
    );
    assert_near(
        outline.point_at(px(length - half_gap)),
        (210.0 - half_gap, CENTRE_INSET),
    );
    assert_near(
        outline.point_at(px(length / 2.0)),
        (210.0, 170.0 - CENTRE_INSET),
    );
    let half_top_side = 180.5;
    let corner = 18.0 * std::f32::consts::FRAC_PI_2;
    let half_right_side = 55.5;
    assert_near(
        outline.point_at(px(half_top_side + corner + half_right_side)),
        (420.0 - CENTRE_INSET, 85.0),
    );
}

#[test]
fn gaps_between_pieces_get_thinner_and_then_go_as_pieces_get_more() {
    let edge_length = px(1047.0);
    assert_eq!(gap_between_first_pieces(300, edge_length), 2.0);
    assert_eq!(gap_between_first_pieces(400, edge_length), 1.0);
    assert_eq!(gap_between_first_pieces(600, edge_length), 0.0);
}

#[test]
fn every_piece_keeps_its_place_on_edge_however_many_pieces_there_are() {
    let edge_length = px(1047.0);
    let spans = piece_spans(&equal_pieces(2000), edge_length, REM_SIZE);
    assert_eq!(spans.len(), 2000);
    assert!(spans.iter().all(|span| span.end > span.start));
    let last_end = f32::from(spans[spans.len() - 1].end);
    assert!(
        (last_end - f32::from(edge_length + TOP_GAP / 2.0)).abs() < 0.1,
        "{last_end}"
    );
}

#[test]
fn piece_with_no_text_is_thinnest_and_others_share_rest_by_their_text() {
    let book_edge = BookEdge {
        pieces: [0.0, 0.25, 0.75]
            .into_iter()
            .map(|book_share| Piece {
                book_share,
                read_share: 0.0,
                is_selected: false,
            })
            .collect(),
        marks: Vec::new(),
    };
    let lengths: Vec<f32> = piece_spans(&book_edge, px(107.0), REM_SIZE)
        .iter()
        .map(|span| f32::from(span.end - span.start))
        .collect();
    assert_eq!(lengths, [1.0, 26.0, 76.0]);
}
