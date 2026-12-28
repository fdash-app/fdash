//! Tells the encodings of one byte apart: western, unless the words speak for a language of central Europe.

use crate::TextEncoding;

/// Words with a byte over 127 that are looked at. More of them say nothing new.
const MOST_WORDS: usize = 2000;
/// A longer run of letters is no word, and the rest of it says nothing new.
const LONGEST_WORD: usize = 64;

/// The letters beside those of ASCII in one language, or in some that share theirs.
type Alphabet = &'static str;

const WESTERN: [Alphabet; 9] = [
    // French
    "àâæçéèêëîïôœùûüÿ",
    // German, Swedish, Finnish, Estonian
    "äöüßåéõšž",
    // Danish, Norwegian
    "æøåéèêóòôäöü",
    // Spanish, Galician
    "áéíóúüñï",
    // Portuguese
    "áâãàçéêíóôõúü",
    // Italian
    "àèéìíîòóùú",
    // Catalan
    "àçèéíïòóúü",
    // Dutch
    "áäèéêëíïóöúü",
    // Icelandic
    "áðéíóúýþæö",
];

const CENTRAL: [Alphabet; 6] = [
    // Czech
    "áčďéěíňóřšťúůýž",
    // Slovak
    "áäčďéíĺľňóôŕšťúýž",
    // Polish
    "ąćęłńóśźż",
    // Hungarian
    "áéíóöőúüű",
    // Croatian, Slovene
    "čćđšž",
    // Romanian
    "ăâîşţ",
];

/// Consonants whose bytes are vowels in the West: `Sřren` is Søren, `včera` is no `vèera`.
const CONSONANTS: &str = "čćďňř";
/// Long consonants, which are the vowels of their syllable (`vŕba`, `stĺp`). Their bytes are `à` and `å` in the West.
const SYLLABIC: &str = "ŕĺ";
const VOWELS: &str = "aeiouyáéíóúýäëöüâîôěůąęőű";

fn is_vowel(letter: char) -> bool {
    VOWELS.contains(letter)
}

fn is_letter(it: char) -> bool {
    it.is_alphabetic() && !matches!(it, 'ª' | 'º' | 'µ')
}

/// What of a word, in small letters, no language with this alphabet writes: another letter, a sign between two letters, and in
/// central Europe a letter alone, a consonant without a vowel beside it and a long one that is not between two consonants.
fn odd_in(word: &[char], alphabet: Alphabet, is_central: bool) -> usize {
    let at = |index: Option<usize>| index.and_then(|index| word.get(index)).copied();
    let is_odd = |(index, letter): (usize, &char)| {
        let sides = [at(index.checked_sub(1)), at(index.checked_add(1))];
        if letter.is_ascii() {
            return false;
        }
        if letter.is_control() {
            return true;
        }
        if !is_letter(*letter) {
            return sides.iter().all(|side| side.is_some_and(is_letter));
        }
        let is_alone = !sides.iter().any(|side| side.is_some_and(is_letter));
        let is_stuck =
            CONSONANTS.contains(*letter) && !sides.iter().any(|side| side.is_some_and(is_vowel));
        let is_between = sides
            .iter()
            .all(|side| side.is_some_and(|side| is_letter(side) && !is_vowel(side)));
        let is_not_long = SYLLABIC.contains(*letter) && !is_between;
        !alphabet.contains(*letter) || is_central && (is_alone || is_stuck || is_not_long)
    };
    word.iter().enumerate().filter(|it| is_odd(*it)).count()
}

/// The least that speaks against these words, read as one language of `alphabets`.
fn against(words: &[Vec<char>], alphabets: &[Alphabet], is_central: bool) -> usize {
    let odd = |alphabet: &Alphabet| {
        let odd = words.iter().map(|word| odd_in(word, alphabet, is_central));
        odd.sum::<usize>()
    };
    alphabets.iter().map(odd).min().unwrap_or_default()
}

/// The words with a byte over 127, as this encoding reads them, in small letters.
fn words_as(words: &[&[u8]], encoding: TextEncoding) -> Vec<Vec<char>> {
    let read = |word: &&[u8]| {
        let (text, _) = encoding.library().decode_without_bom_handling(word);
        text.chars().flat_map(char::to_lowercase).collect()
    };
    words.iter().map(read).collect()
}

/// Windows-1252 is what a text is without evidence. For another one its words have to fit a language of central Europe better than
/// any western one, and to fit it well: of what is in neither, as of Cyrillic letters, nothing is said.
pub(crate) fn of_one_byte(bytes: &[u8]) -> TextEncoding {
    let words: Vec<_> = bytes
        .split(|byte| byte.is_ascii() && !byte.is_ascii_alphabetic())
        .filter(|word| !word.is_ascii())
        .map(|word| word.get(..LONGEST_WORD).unwrap_or(word))
        .take(MOST_WORDS)
        .collect();
    let western = words_as(&words, TextEncoding::Windows1252);
    let western = against(&western, &WESTERN, false);
    let central = [TextEncoding::Windows1250, TextEncoding::Iso88592].map(|encoding| {
        let words = words_as(&words, encoding);
        // Of two that fit as well, the one that reads more as letters.
        let signs = words.iter().flatten().filter(|it| !is_letter(**it));
        let odd = against(&words, &CENTRAL, true);
        (odd, signs.count(), encoding)
    });
    let fits = |(odd, ..): &(usize, usize, TextEncoding)| {
        *odd < western && odd.saturating_mul(3) <= words.len()
    };
    let best = central.into_iter().filter(fits);
    let best = best.min_by_key(|(odd, signs, _)| (*odd, *signs));
    best.map_or(TextEncoding::Windows1252, |(.., encoding)| encoding)
}

#[cfg(test)]
mod tests {
    use super::of_one_byte;
    use crate::TextEncoding::{self, Iso88592, Windows1250, Windows1252};

    fn told(text: &str, encoding: TextEncoding) -> TextEncoding {
        let (bytes, _, is_lost) = encoding.library().encode(text);
        assert!(!is_lost, "{text} is not in {encoding:?}");
        of_one_byte(&bytes)
    }

    fn assert_told(texts: &[&str], encoding: TextEncoding) {
        let wrong: Vec<_> = texts
            .iter()
            .filter(|text| told(text, encoding) != encoding)
            .collect();
        assert!(wrong.is_empty(), "not {encoding:?}: {wrong:#?}");
    }

    #[test]
    fn western_texts_are_told() {
        let english = "The price of the book is on the first page of it. ".repeat(40);
        for signs in 1..=3 {
            let text = format!("{english}{}", "It was £12 before. ".repeat(signs));
            assert_eq!(told(&text, Windows1252), Windows1252, "{signs}");
        }
        assert_told(
            &[
                "Item,Price\nTea,£2.50\nCoffee,£3.10\n",
                "Price: £5",
                "½ cup sugar / ¼ cup milk / ¾ cup flour",
                "Le cœur de ma sœur bat",
                "œuvre",
                "Sí, señor",
                "Il a dit « oui » puis « non ».",
                "5 × 3 ± 1 µm",
                "It’s “fine” – really… €5",
                "The room has 20 m² and 50 m³, see note¹",
                "Vive la 1ª y el 2º, nº 5",
                "¿Qué? ¡Mañana!",
                "© 2024 Müller®, 20 °C, §5, ¥300",
                "naïve café, Søren, São Paulo, Curaçao, Ærø, Malmö, jalapeño, vis-à-vis",
                "naïve Søren",
                "Søren et Père Noël",
                "José, François, Müller, Åsa, Bjørn, Citroën, Peña, João",
            ],
            Windows1252,
        );
    }

    #[test]
    fn the_western_languages_are_told() {
        assert_told(
            &[
                "Où est passée la fenêtre du garçon ? Déjà là, très près, naïve et sûre.",
                "Très bien",
                "là",
                "Die Straße ist schön, aber die Häuser müssen größer werden. Übermorgen.",
                "Jag är från Malmö och går på gatan. Åtta små öar.",
                "Pääsiäinen on jo täällä, hyvää yötä. Äiti šakki.",
                "Täna õhtul lähme sõbraga jõe äärde, öösel sajab. Žürii.",
                "Rødgrød med fløde på en ø. Jeg er på vej, så vi ses i Århus. Æblet.",
                "Jeg også",
                "Blåbærsyltetøy på brødskive, én til før vi går.",
                "El niño comió piña mañana por la mañana. ¿Cómo estás? Pingüino.",
                "O coração não está à venda, avó e avô vão amanhã às três. Ações.",
                "Perché la città è così? Più tardi andrò al caffè, lunedì.",
                "è vero",
                "L'àvia menja pastís i cafè amb plaça, qüestió col·legi, això és bo, òpera.",
                "Eén coöperatie, geïnteresseerd in reünie, crème brûlée.",
                "Það er gott að vera hér. Þú ert ágætur, ég á bók. Ísland, æði, köttur.",
                "Tá an lá go breá, níl sé fuar.",
            ],
            Windows1252,
        );
    }

    #[test]
    fn texts_that_mix_western_languages_are_told() {
        assert_told(
            &[
                "Månen er på himlen, là pàgina és aquí",
                "L'àvia y la pàgina son de España, señor",
                "På gården: la pàgina, às vezes",
            ],
            Windows1252,
        );
    }

    const CENTRAL_TEXTS: [&str; 19] = [
        "Příliš žluťoučký kůň úpěl ďábelské ódy. Ještě že máme češtinu.",
        "Porada je ve středu v 9:00, přijď prosím včas.",
        "Vážený pane Nováku, děkuji za Váš dopis.",
        "Jméno;Příjmení;Město\nJiří;Dvořák;Plzeň\nLukáš;Černý;Děčín",
        "V Dubé měří řeka tři metry.",
        "Kŕdeľ šťastných ďatľov učí pri ústí Váhu mĺkveho koňa obhrýzať kôru a žrať čerstvé mäso.",
        "Dobrý deň, prosím Vás, koľko to stojí? Ďakujem.",
        "Môžete mi poslať ľahké kŕmidlo pre vtáčiky? Stretnutie je v stredu.",
        "Pchnąć w tę łódź jeża lub ośm skrzyń fig.",
        "Dzień dobry, proszę o wiadomość. Środa, godzina dziewiąta.",
        "Był sobie król, który miał trzy córki. Żył długo i szczęśliwie.",
        "Zażółć gęślą jaźń",
        "Árvíztűrő tükörfúrógép",
        "Jó napot kívánok! A gyűlés szerdán lesz, kérjük, időben érkezzen.",
        "Gojazni đačić s biciklom drži hmelj i finu vatu u džepu nošnje. Ćevapi, čovjek.",
        "Šolski učenci so že včeraj končali vaje, želim vam lep dan, češnja.",
        "Vŕba a stĺp pri ceste, tŕň v päte, vĺča.",
        "Bună ziua, vă rugăm să ne trimiteţi răspunsul până mâine.",
        "Şcoala începe în toamnă, iar copiii învaţă să citească.",
    ];

    #[test]
    fn the_languages_of_central_europe_are_told_in_both_encodings() {
        for encoding in [Windows1250, Iso88592] {
            let of = |text: &&str| told(text, encoding);
            let other: Vec<_> = CENTRAL_TEXTS
                .iter()
                .filter(|text| {
                    // Some read alike in both, and are Windows-1250 then.
                    let alike = told(text, Windows1250) == Windows1250
                        && encoding.library().encode(text).0
                            == Windows1250.library().encode(text).0;
                    of(text) != encoding && !alike
                })
                .map(|text| (*text, of(text)))
                .collect();
            assert!(other.is_empty(), "{encoding:?}: {other:#?}");
        }
    }

    #[test]
    fn a_long_text_with_foreign_names_stays_what_it_is() {
        let french = "Où est passée la fenêtre du garçon ? Déjà là. ".repeat(10);
        assert_eq!(
            told(&format!("{french} Søren, Nuñez, Åsa"), Windows1252),
            Windows1252
        );
        let czech = "Příliš žluťoučký kůň úpěl ďábelské ódy. ".repeat(10);
        for encoding in [Windows1250, Iso88592] {
            assert_eq!(
                told(&format!("{czech} Müller, Göring, Curaçao"), encoding),
                encoding
            );
        }
    }

    #[test]
    fn letters_that_are_in_neither_stay_as_they_were() {
        let cyrillic: Vec<u8> =
            b"\xcf\xf0\xe8\xe2\xe5\xf2 \xec\xe8\xf0 \xfd\xf2\xee \xf2\xe5\xea\xf1\xf2".repeat(9);
        assert_eq!(of_one_byte(&cyrillic), Windows1252);
        let noise: Vec<u8> = (0..=u8::MAX).cycle().take(4096).collect();
        assert_eq!(of_one_byte(&noise), Windows1252);
    }

    /// Too little to go by; the user chooses.
    #[test]
    fn what_is_too_short_may_be_told_wrong() {
        for text in ["před", "včas", "středa", "zeď a loď", "Príď prosím včas."] {
            assert_eq!(told(text, Windows1250), Windows1252, "{text}");
        }
        // Read as `Mĺnen, pŕgina` nothing speaks against Slovak.
        assert_eq!(told("Månen, pàgina", Windows1252), Windows1250);
    }
}
