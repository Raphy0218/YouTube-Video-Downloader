//! Display-layer text shaping for egui, which lays glyphs out strictly
//! left-to-right with no bidi reordering and no Arabic joining.
//!
//! [`display_text`] converts a logical-order string into visual order:
//! Arabic letters are mapped to their presentation forms (initial /
//! medial / final / isolated, including lam-alef ligatures) and the
//! result is reordered with a simplified UAX #9 bidi algorithm.
//! Translation strings themselves are never modified; this runs only
//! where text is handed to egui. Strings with no RTL characters are
//! returned unchanged, so LTR locales pay nothing.
//!
//! Known limits (egui has no complex-text shaping): Indic conjuncts and
//! matra reordering, Thai combining-mark placement, and Pashto letters
//! without Unicode presentation forms render with base glyphs. Word
//! order is still correct for RTL scripts.

/// Convert logical-order text to the visual order egui needs.
pub fn display_text(s: &str) -> String {
    if !s.chars().any(is_rtl_char) {
        return s.to_string();
    }
    let shaped = shape_arabic(s);
    let mut out = String::with_capacity(shaped.len());
    for (i, line) in shaped.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&reorder_line(line));
    }
    out
}

fn is_rtl_char(c: char) -> bool {
    matches!(c,
        '\u{0590}'..='\u{05ff}'   // Hebrew
        | '\u{0600}'..='\u{06ff}' // Arabic
        | '\u{0750}'..='\u{077f}' // Arabic Supplement
        | '\u{08a0}'..='\u{08ff}' // Arabic Extended-A
        | '\u{fb1d}'..='\u{fdff}' // presentation forms A
        | '\u{fe70}'..='\u{feff}') // presentation forms B
}

// ---------------------------------------------------------------------------
// Arabic shaping (presentation forms)
// ---------------------------------------------------------------------------

/// (base, isolated, final, initial, medial); '\0' = form does not exist.
/// Generated from Unicode decomposition data for U+0600..U+06FF letters.
const ARABIC_FORMS: &[(char, char, char, char, char)] = &[
    ('\u{0621}', '\u{fe80}', '\0', '\0', '\0'),
    ('\u{0622}', '\u{fe81}', '\u{fe82}', '\0', '\0'),
    ('\u{0623}', '\u{fe83}', '\u{fe84}', '\0', '\0'),
    ('\u{0624}', '\u{fe85}', '\u{fe86}', '\0', '\0'),
    ('\u{0625}', '\u{fe87}', '\u{fe88}', '\0', '\0'),
    ('\u{0626}', '\u{fe89}', '\u{fe8a}', '\u{fe8b}', '\u{fe8c}'),
    ('\u{0627}', '\u{fe8d}', '\u{fe8e}', '\0', '\0'),
    ('\u{0628}', '\u{fe8f}', '\u{fe90}', '\u{fe91}', '\u{fe92}'),
    ('\u{0629}', '\u{fe93}', '\u{fe94}', '\0', '\0'),
    ('\u{062a}', '\u{fe95}', '\u{fe96}', '\u{fe97}', '\u{fe98}'),
    ('\u{062b}', '\u{fe99}', '\u{fe9a}', '\u{fe9b}', '\u{fe9c}'),
    ('\u{062c}', '\u{fe9d}', '\u{fe9e}', '\u{fe9f}', '\u{fea0}'),
    ('\u{062d}', '\u{fea1}', '\u{fea2}', '\u{fea3}', '\u{fea4}'),
    ('\u{062e}', '\u{fea5}', '\u{fea6}', '\u{fea7}', '\u{fea8}'),
    ('\u{062f}', '\u{fea9}', '\u{feaa}', '\0', '\0'),
    ('\u{0630}', '\u{feab}', '\u{feac}', '\0', '\0'),
    ('\u{0631}', '\u{fead}', '\u{feae}', '\0', '\0'),
    ('\u{0632}', '\u{feaf}', '\u{feb0}', '\0', '\0'),
    ('\u{0633}', '\u{feb1}', '\u{feb2}', '\u{feb3}', '\u{feb4}'),
    ('\u{0634}', '\u{feb5}', '\u{feb6}', '\u{feb7}', '\u{feb8}'),
    ('\u{0635}', '\u{feb9}', '\u{feba}', '\u{febb}', '\u{febc}'),
    ('\u{0636}', '\u{febd}', '\u{febe}', '\u{febf}', '\u{fec0}'),
    ('\u{0637}', '\u{fec1}', '\u{fec2}', '\u{fec3}', '\u{fec4}'),
    ('\u{0638}', '\u{fec5}', '\u{fec6}', '\u{fec7}', '\u{fec8}'),
    ('\u{0639}', '\u{fec9}', '\u{feca}', '\u{fecb}', '\u{fecc}'),
    ('\u{063a}', '\u{fecd}', '\u{fece}', '\u{fecf}', '\u{fed0}'),
    ('\u{0641}', '\u{fed1}', '\u{fed2}', '\u{fed3}', '\u{fed4}'),
    ('\u{0642}', '\u{fed5}', '\u{fed6}', '\u{fed7}', '\u{fed8}'),
    ('\u{0643}', '\u{fed9}', '\u{feda}', '\u{fedb}', '\u{fedc}'),
    ('\u{0644}', '\u{fedd}', '\u{fede}', '\u{fedf}', '\u{fee0}'),
    ('\u{0645}', '\u{fee1}', '\u{fee2}', '\u{fee3}', '\u{fee4}'),
    ('\u{0646}', '\u{fee5}', '\u{fee6}', '\u{fee7}', '\u{fee8}'),
    ('\u{0647}', '\u{fee9}', '\u{feea}', '\u{feeb}', '\u{feec}'),
    ('\u{0648}', '\u{feed}', '\u{feee}', '\0', '\0'),
    ('\u{0649}', '\u{feef}', '\u{fef0}', '\u{fbe8}', '\u{fbe9}'),
    ('\u{064a}', '\u{fef1}', '\u{fef2}', '\u{fef3}', '\u{fef4}'),
    ('\u{0671}', '\u{fb50}', '\u{fb51}', '\0', '\0'),
    ('\u{0677}', '\u{fbdd}', '\0', '\0', '\0'),
    ('\u{0679}', '\u{fb66}', '\u{fb67}', '\u{fb68}', '\u{fb69}'),
    ('\u{067a}', '\u{fb5e}', '\u{fb5f}', '\u{fb60}', '\u{fb61}'),
    ('\u{067b}', '\u{fb52}', '\u{fb53}', '\u{fb54}', '\u{fb55}'),
    ('\u{067e}', '\u{fb56}', '\u{fb57}', '\u{fb58}', '\u{fb59}'),
    ('\u{067f}', '\u{fb62}', '\u{fb63}', '\u{fb64}', '\u{fb65}'),
    ('\u{0680}', '\u{fb5a}', '\u{fb5b}', '\u{fb5c}', '\u{fb5d}'),
    ('\u{0683}', '\u{fb76}', '\u{fb77}', '\u{fb78}', '\u{fb79}'),
    ('\u{0684}', '\u{fb72}', '\u{fb73}', '\u{fb74}', '\u{fb75}'),
    ('\u{0686}', '\u{fb7a}', '\u{fb7b}', '\u{fb7c}', '\u{fb7d}'),
    ('\u{0687}', '\u{fb7e}', '\u{fb7f}', '\u{fb80}', '\u{fb81}'),
    ('\u{0688}', '\u{fb88}', '\u{fb89}', '\0', '\0'),
    ('\u{068c}', '\u{fb84}', '\u{fb85}', '\0', '\0'),
    ('\u{068d}', '\u{fb82}', '\u{fb83}', '\0', '\0'),
    ('\u{068e}', '\u{fb86}', '\u{fb87}', '\0', '\0'),
    ('\u{0691}', '\u{fb8c}', '\u{fb8d}', '\0', '\0'),
    ('\u{0698}', '\u{fb8a}', '\u{fb8b}', '\0', '\0'),
    ('\u{06a4}', '\u{fb6a}', '\u{fb6b}', '\u{fb6c}', '\u{fb6d}'),
    ('\u{06a6}', '\u{fb6e}', '\u{fb6f}', '\u{fb70}', '\u{fb71}'),
    ('\u{06a9}', '\u{fb8e}', '\u{fb8f}', '\u{fb90}', '\u{fb91}'),
    ('\u{06ad}', '\u{fbd3}', '\u{fbd4}', '\u{fbd5}', '\u{fbd6}'),
    ('\u{06af}', '\u{fb92}', '\u{fb93}', '\u{fb94}', '\u{fb95}'),
    ('\u{06b1}', '\u{fb9a}', '\u{fb9b}', '\u{fb9c}', '\u{fb9d}'),
    ('\u{06b3}', '\u{fb96}', '\u{fb97}', '\u{fb98}', '\u{fb99}'),
    ('\u{06ba}', '\u{fb9e}', '\u{fb9f}', '\0', '\0'),
    ('\u{06bb}', '\u{fba0}', '\u{fba1}', '\u{fba2}', '\u{fba3}'),
    ('\u{06be}', '\u{fbaa}', '\u{fbab}', '\u{fbac}', '\u{fbad}'),
    ('\u{06c0}', '\u{fba4}', '\u{fba5}', '\0', '\0'),
    ('\u{06c1}', '\u{fba6}', '\u{fba7}', '\u{fba8}', '\u{fba9}'),
    ('\u{06c5}', '\u{fbe0}', '\u{fbe1}', '\0', '\0'),
    ('\u{06c6}', '\u{fbd9}', '\u{fbda}', '\0', '\0'),
    ('\u{06c7}', '\u{fbd7}', '\u{fbd8}', '\0', '\0'),
    ('\u{06c8}', '\u{fbdb}', '\u{fbdc}', '\0', '\0'),
    ('\u{06c9}', '\u{fbe2}', '\u{fbe3}', '\0', '\0'),
    ('\u{06cb}', '\u{fbde}', '\u{fbdf}', '\0', '\0'),
    ('\u{06cc}', '\u{fbfc}', '\u{fbfd}', '\u{fbfe}', '\u{fbff}'),
    ('\u{06d0}', '\u{fbe4}', '\u{fbe5}', '\u{fbe6}', '\u{fbe7}'),
    ('\u{06d2}', '\u{fbae}', '\u{fbaf}', '\0', '\0'),
    ('\u{06d3}', '\u{fbb0}', '\u{fbb1}', '\0', '\0'),
];

fn arabic_forms(c: char) -> Option<(char, char, char, char)> {
    ARABIC_FORMS
        .binary_search_by_key(&c, |e| e.0)
        .ok()
        .map(|i| {
            let e = ARABIC_FORMS[i];
            (e.1, e.2, e.3, e.4)
        })
}

/// Joining class: 0 = non-joining, 1 = right-joining (joins to previous
/// only), 2 = dual-joining. Letters without presentation forms (some
/// Pashto letters) are classified so neighbours still join toward them.
fn joining_class(c: char) -> u8 {
    if c == '\u{0640}' {
        return 2; // tatweel
    }
    if let Some((_, fin, ini, _)) = arabic_forms(c) {
        if ini != '\0' {
            return 2;
        }
        if fin != '\0' {
            return 1;
        }
        return 0;
    }
    match c {
        // dual-joining without presentation forms
        '\u{067c}' | '\u{0681}' | '\u{0685}' | '\u{069a}' | '\u{06ab}' | '\u{06bc}' => 2,
        // right-joining without presentation forms
        '\u{0689}' | '\u{0693}' | '\u{0696}' | '\u{06cd}' => 1,
        _ => 0,
    }
}

/// Transparent for joining: vowel marks and other combining marks.
fn is_transparent(c: char) -> bool {
    matches!(c,
        '\u{064b}'..='\u{065f}'
        | '\u{0670}'
        | '\u{06d6}'..='\u{06dc}'
        | '\u{06df}'..='\u{06e4}'
        | '\u{06e7}' | '\u{06e8}'
        | '\u{06ea}'..='\u{06ed}')
}

/// Lam-alef ligature forms (isolated, final) for alef variants.
fn lam_alef(alef: char) -> Option<(char, char)> {
    match alef {
        '\u{0622}' => Some(('\u{fef5}', '\u{fef6}')),
        '\u{0623}' => Some(('\u{fef7}', '\u{fef8}')),
        '\u{0625}' => Some(('\u{fef9}', '\u{fefa}')),
        '\u{0627}' => Some(('\u{fefb}', '\u{fefc}')),
        _ => None,
    }
}

fn shape_arabic(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    // Previous / next significant (non-transparent) char index.
    let prev_sig = |mut i: usize| -> Option<char> {
        while i > 0 {
            i -= 1;
            if !is_transparent(chars[i]) {
                return Some(chars[i]);
            }
        }
        None
    };
    let next_sig = |mut i: usize| -> Option<char> {
        while i + 1 < chars.len() {
            i += 1;
            if !is_transparent(chars[i]) {
                return Some(chars[i]);
            }
        }
        None
    };
    let joins_from_prev = |i: usize, c: char| -> bool {
        if joining_class(c) == 0 {
            return false;
        }
        match prev_sig(i) {
            Some(p) => joining_class(p) == 2 || p == '\u{200d}',
            None => false,
        }
    };
    let joins_to_next = |i: usize, c: char| -> bool {
        if joining_class(c) != 2 {
            return false;
        }
        match next_sig(i) {
            Some(n) => joining_class(n) >= 1 || n == '\u{200d}',
            None => false,
        }
    };

    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // Lam-alef ligature (only when directly adjacent).
        if c == '\u{0644}' && i + 1 < chars.len() {
            if let Some((iso, fin)) = lam_alef(chars[i + 1]) {
                out.push(if joins_from_prev(i, c) { fin } else { iso });
                i += 2;
                continue;
            }
        }
        if let Some((iso, fin, ini, med)) = arabic_forms(c) {
            let from_prev = joins_from_prev(i, c);
            let to_next = joins_to_next(i, c);
            let form = match (from_prev, to_next) {
                (true, true) if med != '\0' => med,
                (true, _) if fin != '\0' => fin,
                (false, true) if ini != '\0' => ini,
                _ => iso,
            };
            out.push(form);
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// Simplified UAX #9 bidi reordering (single paragraph, no embeddings)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BidiClass {
    L,
    R,
    Al,
    En,
    An,
    Et,
    Es,
    Cs,
    Nsm,
    Ws,
    On,
}

fn bidi_class(c: char) -> BidiClass {
    use BidiClass::*;
    match c {
        '0'..='9' | '\u{06f0}'..='\u{06f9}' => En,
        '\u{0660}'..='\u{0669}' => An,
        '\u{0591}'..='\u{05bd}'
        | '\u{05bf}'
        | '\u{05c1}'
        | '\u{05c2}'
        | '\u{05c4}'
        | '\u{05c5}'
        | '\u{05c7}'
        | '\u{064b}'..='\u{065f}'
        | '\u{0670}'
        | '\u{06d6}'..='\u{06dc}'
        | '\u{06df}'..='\u{06e4}'
        | '\u{06e7}'
        | '\u{06e8}'
        | '\u{06ea}'..='\u{06ed}'
        | '\u{0300}'..='\u{036f}'
        | '\u{20d0}'..='\u{20ff}'
        | '\u{fe20}'..='\u{fe2f}' => Nsm,
        '\u{0590}'..='\u{05ff}' | '\u{fb1d}'..='\u{fb4f}' => R,
        '\u{0600}'..='\u{06ff}'
        | '\u{0750}'..='\u{077f}'
        | '\u{08a0}'..='\u{08ff}'
        | '\u{fb50}'..='\u{fdff}'
        | '\u{fe70}'..='\u{feff}' => Al,
        ' ' | '\t' => Ws,
        '+' | '-' => Es,
        ',' | '.' | '/' | ':' => Cs,
        '$' | '%' | '#' | '\u{00a2}'..='\u{00a5}' => Et,
        _ if c.is_alphabetic() => L,
        _ => On,
    }
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        _ => c,
    }
}

/// Reorder one line. Long RTL lines are pre-wrapped into logical chunks
/// first: egui wraps visual-order text left-to-right, which would put
/// wrapped lines in reverse logical order. Chunking at word boundaries
/// keeps each chunk on one visual line at typical card widths.
fn reorder_line(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let base_rtl = chars.iter().find_map(|&c| match bidi_class(c) {
        BidiClass::L => Some(false),
        BidiClass::R | BidiClass::Al => Some(true),
        _ => None,
    });
    let Some(base_rtl) = base_rtl else {
        return line.to_string();
    };
    if base_rtl && chars.len() > 64 {
        let mut chunks: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut cur_len = 0usize;
        for word in line.split(' ') {
            let wlen = word.chars().count();
            if cur_len > 0 && cur_len + 1 + wlen > 64 {
                chunks.push(std::mem::take(&mut cur));
                cur_len = 0;
            }
            if cur_len > 0 {
                cur.push(' ');
                cur_len += 1;
            }
            cur.push_str(word);
            cur_len += wlen;
        }
        if !cur.is_empty() {
            chunks.push(cur);
        }
        if chunks.len() > 1 {
            return chunks
                .iter()
                .map(|ch| reorder_chunk(ch, true))
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
    reorder_chunk(line, base_rtl)
}

fn reorder_chunk(line: &str, base_rtl: bool) -> String {
    use BidiClass::*;
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let base_level: u8 = if base_rtl { 1 } else { 0 };
    let mut classes: Vec<BidiClass> = chars.iter().map(|&c| bidi_class(c)).collect();

    // W5/W6-lite: ET next to EN becomes EN; remaining ET/ES/CS are neutral.
    for i in 0..classes.len() {
        if classes[i] == Et {
            let near_en =
                (i > 0 && classes[i - 1] == En) || (i + 1 < classes.len() && classes[i + 1] == En);
            classes[i] = if near_en { En } else { On };
        }
        if matches!(classes[i], Es | Cs) {
            let between_en =
                i > 0 && i + 1 < classes.len() && classes[i - 1] == En && classes[i + 1] == En;
            classes[i] = if between_en { En } else { On };
        }
    }
    // NSM takes the class of the previous character (W1).
    let mut prev_class = On;
    for cl in classes.iter_mut() {
        if *cl == Nsm {
            *cl = prev_class;
        }
        prev_class = *cl;
    }
    // EN after AL becomes AN (W3-lite: treat like AN for levels).
    {
        let mut last_strong = None;
        for cl in classes.iter_mut() {
            match *cl {
                L | R | Al => last_strong = Some(*cl),
                En if last_strong == Some(Al) => *cl = An,
                _ => {}
            }
        }
    }
    // Neutral resolution (N1/N2): EN/AN count as R.
    let dir_of = |cl: BidiClass| -> Option<bool> {
        match cl {
            L => Some(false),
            R | Al | En | An => Some(true),
            _ => None,
        }
    };
    let mut resolved = classes.clone();
    let mut i = 0;
    while i < classes.len() {
        if dir_of(classes[i]).is_none() {
            let start = i;
            while i < classes.len() && dir_of(classes[i]).is_none() {
                i += 1;
            }
            let before = if start > 0 {
                dir_of(classes[start - 1])
            } else {
                Some(base_rtl)
            };
            let after = if i < classes.len() {
                dir_of(classes[i])
            } else {
                Some(base_rtl)
            };
            let rtl = match (before, after) {
                (Some(a), Some(b)) if a == b => a,
                _ => base_rtl,
            };
            for slot in resolved.iter_mut().take(i).skip(start) {
                *slot = if rtl { R } else { L };
            }
        } else {
            i += 1;
        }
    }
    // Implicit levels (I1/I2).
    let levels: Vec<u8> = resolved
        .iter()
        .map(|&cl| match (base_level.is_multiple_of(2), cl) {
            (true, R) | (true, Al) => base_level + 1,
            (true, En) | (true, An) => base_level + 2,
            (false, L) | (false, En) | (false, An) => base_level + 1,
            _ => base_level,
        })
        .collect();
    // L2 reordering.
    let mut order: Vec<usize> = (0..chars.len()).collect();
    let max_level = *levels.iter().max().unwrap_or(&0);
    let min_odd = levels.iter().copied().filter(|l| l % 2 == 1).min();
    if let Some(min_odd) = min_odd {
        for level in (min_odd..=max_level).rev() {
            let mut j = 0;
            while j < order.len() {
                if levels[order[j]] >= level {
                    let start = j;
                    while j < order.len() && levels[order[j]] >= level {
                        j += 1;
                    }
                    order[start..j].reverse();
                } else {
                    j += 1;
                }
            }
        }
    }
    order
        .iter()
        .map(|&idx| {
            let c = chars[idx];
            if levels[idx] % 2 == 1 {
                mirror(c)
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ltr_unchanged() {
        assert_eq!(display_text("Download 123 (MP4)"), "Download 123 (MP4)");
        assert_eq!(display_text("ダウンロード"), "ダウンロード");
        assert_eq!(display_text("Русский"), "Русский");
    }

    #[test]
    fn hebrew_word_order_reversed() {
        // Logical: "שלום עולם" -> visual order is the reverse string.
        assert_eq!(display_text("שלום עולם"), "םלוע םולש");
    }

    #[test]
    fn hebrew_with_number_and_latin() {
        // "יש 3 קבצים" - number stays readable between the words.
        let out = display_text("יש 3 קבצים");
        assert_eq!(out, "םיצבק 3 שי");
        // Embedded Latin keeps its internal order.
        let out = display_text("הורד MP4 עכשיו");
        assert_eq!(out, "וישכע MP4 דרוה");
    }

    #[test]
    fn arabic_shaping_and_order() {
        // "سلام" = seen initial, lam-alef final ligature, meem isolated;
        // visual order reverses the three glyphs.
        let out = display_text("سلام");
        assert_eq!(out, "\u{fee1}\u{fefc}\u{feb3}");
        // "الكتاب" shapes with joined letters, no isolated forms inside.
        let out = display_text("الكتاب");
        // Word-initial alef is isolated; the alef after teh is final form.
        assert_eq!(out.matches('\u{fe8d}').count(), 1);
        assert!(out.contains('\u{fe8e}'));
        assert_eq!(out.chars().count(), "الكتاب".chars().count());
    }

    #[test]
    fn arabic_with_placeholder_path() {
        // Path (LTR) at logical end lands on the visual left, intact.
        let out = display_text("تم الحفظ في C:\\Users\\test\\file.mp4");
        assert!(out.starts_with("C:\\Users\\test\\file.mp4"));
    }

    #[test]
    fn brackets_mirrored_in_rtl() {
        let out = display_text("שלום (עולם)");
        assert!(out.starts_with("(םלוע)"));
    }

    #[test]
    fn zwnj_breaks_joining() {
        // Persian می‌خواهم with ZWNJ: yeh before ZWNJ must not join forward.
        let out = display_text("می\u{200c}خواهم");
        assert!(out.contains('\u{200c}'));
    }

    #[test]
    fn long_rtl_line_prewrapped_in_logical_order() {
        let line = "א ".repeat(50);
        let out = display_text(line.trim_end());
        assert!(out.contains('\n'));
    }
}
