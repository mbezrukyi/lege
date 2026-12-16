use content::{ChapterIndex, CharacterCount, LinkTarget};
use layout::LinkOfThePage;

use super::{AfterALetter, LinkLabels};

fn links(count: usize) -> Vec<LinkOfThePage> {
    (0..count)
        .map(|index| LinkOfThePage {
            characters: CharacterCount(index * 10)..CharacterCount(index * 10 + 5),
            target: LinkTarget::InBook {
                chapter: ChapterIndex(index),
                anchor: None,
            },
        })
        .collect()
}

fn to_chapter(index: usize) -> AfterALetter {
    AfterALetter::Follow(LinkTarget::InBook {
        chapter: ChapterIndex(index),
        anchor: None,
    })
}

fn letters_of(labels: &LinkLabels) -> Vec<&str> {
    labels
        .that_still_fit()
        .iter()
        .map(|label| label.letters.as_str())
        .collect()
}

#[test]
fn a_page_with_no_link_has_no_link_labels() {
    assert!(LinkLabels::of(&[]).is_none());
}

#[test]
fn up_to_26_links_get_one_letter_each() {
    let labels = LinkLabels::of(&links(26)).unwrap();
    let letters = letters_of(&labels);
    assert_eq!(letters.len(), 26);
    assert_eq!(letters[0], "a");
    assert_eq!(letters[25], "z");
}

#[test]
fn past_26_links_every_link_gets_two_letters() {
    let labels = LinkLabels::of(&links(27)).unwrap();
    let letters = letters_of(&labels);
    assert_eq!(letters.len(), 27);
    assert_eq!(letters[0], "aa");
    assert_eq!(letters[25], "az");
    assert_eq!(letters[26], "ba");
}

#[test]
fn the_letter_of_a_label_follows_its_link() {
    let mut labels = LinkLabels::of(&links(3)).unwrap();
    assert_eq!(labels.type_letter('c'), to_chapter(2));
}

#[test]
fn a_label_of_two_letters_is_followed_at_its_last_letter() {
    let mut labels = LinkLabels::of(&links(30)).unwrap();
    assert_eq!(labels.type_letter('b'), AfterALetter::MoreLettersToCome);
    assert_eq!(letters_of(&labels), ["ba", "bb", "bc", "bd"]);
    assert_eq!(labels.type_letter('d'), to_chapter(29));
}

#[test]
fn a_letter_that_starts_no_label_fits_none() {
    let mut labels = LinkLabels::of(&links(3)).unwrap();
    assert_eq!(labels.type_letter('x'), AfterALetter::NoLabelFits);
    let mut labels = LinkLabels::of(&links(30)).unwrap();
    assert_eq!(labels.type_letter('b'), AfterALetter::MoreLettersToCome);
    assert_eq!(labels.type_letter('z'), AfterALetter::NoLabelFits);
}
