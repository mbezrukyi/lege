use percent_encoding::percent_decode_str;
use rbook::Epub;
use rbook::epub::manifest::EpubManifestEntry;

use crate::{SIGN_BEFORE_ANCHOR, SIGN_BEFORE_QUERY};

pub(crate) fn find_link_target<'a>(
    epub: &'a Epub,
    referrer_href: &str,
    href: &str,
) -> Option<EpubManifestEntry<'a>> {
    match path_in(href).is_empty() {
        true => file_at(epub, referrer_href),
        false => find(epub, referrer_href, href),
    }
}

pub(crate) fn find<'a>(
    epub: &'a Epub,
    referrer_href: &str,
    href: &str,
) -> Option<EpubManifestEntry<'a>> {
    let path = Some(path_in(href)).filter(|path| !path.is_empty())?;
    file_at(epub, &resolve(referrer_href, path)).or_else(|| {
        let decoded_path = percent_decode_str(path).decode_utf8_lossy();
        file_at(epub, &resolve(referrer_href, &decoded_path))
    })
}

fn path_in(href: &str) -> &str {
    href.split([SIGN_BEFORE_QUERY, SIGN_BEFORE_ANCHOR])
        .next()
        .unwrap_or_default()
}

fn file_at<'a>(epub: &'a Epub, href: &str) -> Option<EpubManifestEntry<'a>> {
    let manifest = epub.manifest();
    manifest
        .iter()
        .find(|file| file.href().as_str() == href)
        .or_else(|| manifest.iter().find(|file| file.href().decode() == href))
}

fn resolve(referrer_href: &str, path: &str) -> String {
    if path.starts_with('/') {
        return path.to_string();
    }
    let mut segments: Vec<&str> = referrer_href.split('/').collect();
    segments.pop();
    for segment in path.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                segments.pop();
            }
            name => segments.push(name),
        }
    }
    segments.join("/")
}

#[cfg(test)]
mod tests;
