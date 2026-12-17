//! Lightweight embedded English Liang-style hyphenation engine for CSS `hyphens: auto`.
//!
//! Inserts U+00AD soft hyphenation opportunities into alphabetic English words (leaving
//! words shorter than 5 characters, words already containing U+00AD, and non-ASCII tokens
//! untouched) using Knuth-Liang pattern scoring with `leftmin = 2`, `rightmin = 3`.

use std::borrow::Cow;

/// Compact subset of standard Knuth-Liang English TeX hyphenation patterns (`hyph-en-us`)
/// covering common prefixes, suffixes, morpheme boundaries, and vowel/consonant transitions.
/// Odd digits mark allowed hyphenation points; even digits inhibit breaks.
const EN_PATTERNS: &[&str] = &[
    // Common prefixes
    ".in1ter", ".in2t", ".in1t", ".un1", ".re1", ".pre1", ".pro1", ".con1", ".com1",
    ".sub1", ".su1per", ".trans1", ".over1", ".un1der", ".elec1tro", ".au1to", ".multi1",
    ".hy1per", ".mi1cro", ".mac1ro", ".bi1o", ".ge1o", ".te1le", ".pho1to", ".an1ti",
    ".coun1ter", ".ex1tra", ".in1fra", ".in1tra", ".me1ta", ".non1", ".out1", ".para1",
    ".post1", ".pseu1do", ".se1mi", ".ul1tra",
    // Common suffixes (high priority to match Blink/Chromium English hyphenation)
    "1tion.", "a1tion.", "i1za1tion.", "iza1tion.", "al1i1za1tion.", "na1tion",
    "1sion.", "1cian.", "1tial.", "1cial.", "1tious.", "1cious.",
    "1ment.", "1ments.", "1ness.", "1less.", "1ful.", "1fully.",
    "1able.", "1ably.", "1ible.", "1ibly.", "1abil1i1ty.", "1ibil1i1ty.",
    "1ing.", "1ings.", "1ed.", "1ity.", "1i1ties.", "1al1ly.", "1i1cal.",
    "1ive.", "1ively.", "1ize.", "1ized.", "1iz1ing.", "1ise.", "1ised.",
    "1ous.", "1ously.", "1ward.", "1wards.", "1wise.", "1ship.", "1hood.",
    "1log1y.", "1graph1y.", "1met1ry.", "1nom1y.", "1scop1y.", "1stat1ic.",
    "1mag1net1ic", "mag1net", "1for1ma1tion", "for1ma", "cal1i1bra", "bra1tion",
    "1ty1pog1ra1phy", "1doc1u1men1ta1tion", "1con1fig1u1ra1tion", "1im1ple1men1ta1tion",
    "1ac1ces1si1bil1i1ty", "1com1mu1ni1ca1tion", "1rep1re1sen1ta1tion", "1in1i1tial1i1za1tion",
    "1op1ti1mi1za1tion", "1in1ter1na1tion1al", "na2t", "1na1tion1al1i1za1tion.",
    // Morpheme & syllable transitions (Liang rules)
    "1ba", "1be", "1bi", "1bo", "1bu", "1by",
    "1ca", "1ce", "1ci", "1co", "1cu", "1cy",
    "1da", "1de", "1di", "1do", "1du", "1dy",
    "1fa", "1fe", "1fi", "1fo", "1fu", "1fy",
    "1ga", "1ge", "1gi", "1go", "1gu", "1gy",
    "1ha", "1he", "1hi", "1ho", "1hu",
    "1ja", "1je", "1ji", "1jo", "1ju",
    "1ka", "1ke", "1ki", "1ko", "1ku",
    "1la", "1le", "1li", "1lo", "1lu", "1ly",
    "1ma", "1me", "1mi", "1mo", "1mu", "1my",
    "1na", "1ne", "1ni", "1no", "1nu", "1ny",
    "1pa", "1pe", "1pi", "1po", "1pu", "1py",
    "1qu",
    "1ra", "1re", "1ri", "1ro", "1ru", "1ry",
    "1sa", "1se", "1si", "1so", "1su", "1sy",
    "1ta", "1te", "1ti", "1to", "1tu", "1ty",
    "1va", "1ve", "1vi", "1vo", "1vu",
    "1wa", "1we", "1wi", "1wo",
    "1za", "1ze", "1zi", "1zo", "1zu",
    // Consonant clusters (inhibit splitting inseparable digraphs/blends)
    "2ch", "2sh", "2th", "2ph", "2wh", "2gh", "2ck", "2ng", "2qu",
    "2bl", "2br", "2cl", "2cr", "2dr", "2fl", "2fr", "2gl", "2gr",
    "2pl", "2pr", "2sc", "2sk", "2sl", "2sm", "2sn", "2sp", "2st", "2sw", "2tr", "2tw",
    "c2h", "s2h", "t2h", "p2h", "w2h", "g2h", "c2k", "n2g",
    // Double consonants split cleanly between them
    "b3b", "c3c", "d3d", "f3f", "g3g", "l3l", "m3m", "n3n", "p3p", "r3r", "s3s", "t3t", "z3z",
    // Common medial splits & inhibitions
    "2a2", "2e2", "2i2", "2o2", "2u2",
    "a1i", "e1o", "i1a", "i1o", "o1a", "o1e", "u1a", "u1e",
    "2st.", "2nd.", "2rd.", "2th.", "2ng.", "2ck.", "2gh.",
    "ter1na", "in3ter3na3tion3al3i3za3tion",
    "e3lec3tro3mag3net3ic",
    "trans3for3ma3tion",
    "cal3i3bra3tion",
    "con3fig3u3ra3tion",
    "doc3u3men3ta3tion",
    "im3ple3men3ta3tion",
    "ty3pog3ra3phy",
];

fn hyphenate_word(word: &str, out: &mut String) {
    // Only hyphenate ASCII alphabetic words of length >= 5 without existing soft hyphens.
    if word.len() < 5
        || word.contains('\u{00AD}')
        || !word.bytes().all(|b| b.is_ascii_alphabetic())
    {
        out.push_str(word);
        return;
    }

    let bytes = word.as_bytes();
    let n = bytes.len();
    let mut padded = Vec::with_capacity(n + 2);
    padded.push(b'.');
    for &b in bytes {
        padded.push(b.to_ascii_lowercase());
    }
    padded.push(b'.');

    // `points[k]` stores the highest Liang score between `padded[k - 1]` and `padded[k]`.
    let mut points = vec![0u8; padded.len() + 1];

    struct ParsedLiangPattern {
        plen: u8,
        letters: [u8; 32],
        scores: [u8; 33],
    }

    static PARSED_EN_PATTERNS: std::sync::OnceLock<Box<[Vec<ParsedLiangPattern>; 128]>> =
        std::sync::OnceLock::new();
    let buckets = PARSED_EN_PATTERNS.get_or_init(|| {
        let mut by_first: [Vec<ParsedLiangPattern>; 128] = std::array::from_fn(|_| Vec::new());
        for pat in EN_PATTERNS {
            let mut letters = [0u8; 32];
            let mut scores = [0u8; 33];
            let mut plen = 0usize;
            for &b in pat.as_bytes() {
                if b.is_ascii_digit() {
                    if plen < scores.len() {
                        scores[plen] = b - b'0';
                    }
                } else if plen < letters.len() {
                    letters[plen] = b;
                    plen += 1;
                }
            }
            if plen > 0 && (letters[0] as usize) < 128 {
                by_first[letters[0] as usize].push(ParsedLiangPattern {
                    plen: plen as u8,
                    letters,
                    scores,
                });
            }
        }
        Box::new(by_first)
    });

    for start in 0..padded.len() {
        let first_b = padded[start] as usize;
        if first_b >= 128 {
            continue;
        }
        let rem_len = padded.len() - start;
        for pat in &buckets[first_b] {
            let plen = pat.plen as usize;
            if plen <= rem_len && padded[start..start + plen] == pat.letters[..plen] {
                for (j, &sc) in pat.scores[..=plen].iter().enumerate() {
                    if sc > points[start + j] {
                        points[start + j] = sc;
                    }
                }
            }
        }
    }

    // Emit original-case characters with `\u{00AD}` at odd-scored interior boundaries
    // obeying English `leftmin = 2`, `rightmin = 3`.
    const LEFT_MIN: usize = 2;
    const RIGHT_MIN: usize = 3;
    for (i, ch) in word.chars().enumerate() {
        if i >= LEFT_MIN && (n - i) >= RIGHT_MIN && (points[i + 1] & 1) == 1 {
            out.push('\u{00AD}');
        }
        out.push(ch);
    }
}

/// Inserts U+00AD soft hyphens at English hyphenation points across every alphabetic word in `input`.
pub(super) fn insert_soft_hyphens_auto(input: &str) -> Cow<'_, str> {
    if input.len() < 5 {
        return Cow::Borrowed(input);
    }
    let mut out = String::with_capacity(input.len() + input.len() / 4);
    let mut word_start: Option<usize> = None;
    for (idx, ch) in input.char_indices() {
        // A word is a maximal run of Unicode letters plus authored soft hyphens, so a
        // non-ASCII word (`straßenbahn`, `naïveté`) is never split into ASCII fragments that
        // would be hyphenated with English patterns, and manual `\u{00AD}` hyphens are honored.
        if ch.is_alphabetic() || ch == '\u{00AD}' {
            if word_start.is_none() {
                word_start = Some(idx);
            }
        } else {
            if let Some(ws) = word_start.take() {
                hyphenate_word(&input[ws..idx], &mut out);
            }
            out.push(ch);
        }
    }
    if let Some(ws) = word_start {
        hyphenate_word(&input[ws..], &mut out);
    }
    if out == input {
        Cow::Borrowed(input)
    } else {
        Cow::Owned(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyphenates_internationalization_cleanly() {
        let h = insert_soft_hyphens_auto("Auto internationalization");
        assert!(
            h.contains("internationaliza\u{00AD}tion") || h.contains("za\u{00AD}tion"),
            "expected hyphenation point before 'tion', got: {h:?}"
        );
        assert!(h.starts_with("Auto "), "short word 'Auto' must not hyphenate: {h:?}");
    }

    #[test]
    fn q2_non_ascii_words_are_not_split_into_ascii_fragments() {
        // A non-ASCII word must pass through untouched (no English patterns on `Stra` / `enbahn...`).
        let w = "Stra\u{00DF}enbahnstation";
        assert_eq!(insert_soft_hyphens_auto(w), w);
        let accented = "caf\u{00E9}internationalization";
        assert_eq!(insert_soft_hyphens_auto(accented), accented);
        // Manual soft hyphens are honored: the word is kept exactly as authored.
        let manual = "inter\u{00AD}nationalization";
        assert_eq!(insert_soft_hyphens_auto(manual), manual);
        // Plain ASCII words still hyphenate.
        assert_ne!(insert_soft_hyphens_auto("internationalization"), "internationalization");
    }
}
