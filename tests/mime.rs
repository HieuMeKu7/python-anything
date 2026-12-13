//! Mail decoding for recorded SMTP effects: encoded-word headers and part bodies in
//! windows-1252 (printable punctuation in 0x80..=0x9F), Latin-1 (byte for byte) and the
//! common charsets, with an unknown label kept as its bytes.

use python_anything::mime::format_email;

#[test]
fn windows_1252_header_and_quoted_printable_body_decode() {
    let mail = "Subject: =?windows-1252?Q?=80_=93hi=94?=\r\n\
                Content-Type: text/plain; charset=\"windows-1252\"\r\n\
                Content-Transfer-Encoding: quoted-printable\r\n\
                \r\n\
                =93hi=94 costs =805\r\n";
    let out = format_email(mail);
    assert!(out.contains("Subject: € “hi”\n"), "{out}");
    assert!(out.contains("part text/plain\n“hi” costs €5\n"), "{out}");
    assert!(!out.contains('\u{80}') && !out.contains('\u{93}'), "{out}");
}

#[test]
fn latin1_header_decodes_byte_for_byte() {
    let out = format_email("Subject: =?ISO-8859-1?Q?Caf=E9?=\r\n\r\n");
    assert!(out.contains("Subject: Café\n"), "{out}");
}

#[test]
fn iso_2022_jp_encoded_words_stay_separate_in_a_header() {
    let out = format_email(
        "Subject: =?iso-2022-jp?Q?=1B$B$\"=1B(B?= =?iso-2022-jp?Q?=1B$B$\"=1B(B?=\r\n\r\n",
    );
    assert!(out.contains("Subject: ああ\n"), "{out}");
}

#[test]
fn utf_16_body_reads_the_bom() {
    let mail = "Content-Type: text/plain; charset=\"utf-16\"\r\n\
                Content-Transfer-Encoding: base64\r\n\
                \r\n\
                /v8AQQ==\r\n";
    let out = format_email(mail);
    assert!(out.contains("part text/plain\nA\n"), "{out}");
}

#[test]
fn headers_with_multibyte_text_around_encoded_words_decode() {
    // Plain multibyte text, as a mailer that needs no encoding writes it.
    let out = format_email("Subject: é\r\n\r\n");
    assert!(out.contains("Subject: é\n"), "{out}");
    // An encoded word followed by multibyte text.
    let out = format_email("Subject: =?UTF-8?Q?a?=é\r\n\r\n");
    assert!(out.contains("Subject: aé\n"), "{out}");
    // An ASCII encoded word, unchanged.
    let out = format_email("Subject: =?UTF-8?Q?hello?=\r\n\r\n");
    assert!(out.contains("Subject: hello\n"), "{out}");
    // Multibyte text before an encoded word: the search for `=?` must step over
    // the whole first character, not into the middle of it.
    let out = format_email("Subject: é =?UTF-8?Q?a?=\r\n\r\n");
    assert!(out.contains("Subject: é a\n"), "{out}");
}

/// A message with the subject and the body in `charset`, as an encoded word and base64.
fn encoded(charset: &str, subject_b64: &str, body_b64: &str) -> String {
    format!(
        "Subject: =?{charset}?B?{subject_b64}?=\r\n\
         Content-Type: text/plain; charset=\"{charset}\"\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         {body_b64}\r\n"
    )
}

#[test]
fn common_charsets_decode_in_headers_and_bodies() {
    // ISO-8859-2 "Zażółć".
    let out = format_email("Subject: =?iso-8859-2?B?WmG/87Pm?=\r\n\r\n");
    assert!(out.contains("Subject: Zażółć\n"), "{out}");

    // KOI8-R "привет" in a quoted-printable body.
    let mail = "Content-Type: text/plain; charset=\"koi8-r\"\r\n\
                Content-Transfer-Encoding: quoted-printable\r\n\
                \r\n\
                =D0=D2=C9=D7=C5=D4\r\n";
    let out = format_email(mail);
    assert!(out.contains("part text/plain\nпривет\n"), "{out}");

    // Shift_JIS "こんにちは" in a base64 body.
    let mail = "Content-Type: text/plain; charset=\"shift_jis\"\r\n\
                Content-Transfer-Encoding: base64\r\n\
                \r\n\
                grGC8YLJgr+CzQ==\r\n";
    let out = format_email(mail);
    assert!(out.contains("part text/plain\nこんにちは\n"), "{out}");

    // windows-1251 "Привет" in both a header and a body.
    let out = format_email(&encoded("windows-1251", "z/Do4uXy", "z/Do4uXy"));
    assert!(out.contains("Subject: Привет\n"), "{out}");
    assert!(out.contains("part text/plain\nПривет\n"), "{out}");
}

#[test]
fn windows_1251_texts_decode_and_stay_distinct() {
    let privet = format_email(&encoded("windows-1251", "z/Do4uXy", "z/Do4uXy"));
    let proschai = format_email(&encoded("windows-1251", "z/Du+eDp", "z/Du+eDp"));
    assert!(privet.contains("Subject: Привет\n"), "{privet}");
    assert!(privet.contains("part text/plain\nПривет\n"), "{privet}");
    assert!(proschai.contains("Subject: Прощай\n"), "{proschai}");
    assert_ne!(privet, proschai, "{privet}\n{proschai}");
}

#[test]
fn two_different_texts_in_an_unknown_charset_do_not_read_as_the_same() {
    // The same words, declared in a label the parser does not know.
    let privet = encoded("x-no-such-charset", "z/Do4uXy", "z/Do4uXy");
    let proschai = encoded("x-no-such-charset", "z/Du+eDp", "z/Du+eDp");
    let (a, b) = (format_email(&privet), format_email(&proschai));
    assert_ne!(a, b, "{a}\n{b}");
    assert!(a.contains("x-no-such-charset bytes:"), "{a}");
    assert!(!a.contains('\u{fffd}'), "{a}");
    assert_eq!(a, format_email(&privet));
}

#[test]
fn bytes_that_are_not_utf8_are_kept_not_replaced() {
    let a = format_email("Subject: x\r\nContent-Transfer-Encoding: base64\r\n\r\n/wA=\r\n");
    let b = format_email("Subject: x\r\nContent-Transfer-Encoding: base64\r\n\r\n/gA=\r\n");
    assert_ne!(a, b, "{a}\n{b}");
    assert!(a.contains("utf-8 bytes: ff00"), "{a}");
}

#[test]
fn the_headers_a_reply_or_a_reader_goes_by_are_part_of_the_message() {
    let plain = format_email("From: a@x.test\r\nSubject: s\r\n\r\nbody\r\n");
    let with = format_email(
        "From: a@x.test\r\nSubject: s\r\nReply-To: attacker@evil.test\r\nX-Priority: 1\r\n\
         In-Reply-To: <1@x.test>\r\nList-Unsubscribe: <mailto:u@x.test>\r\n\r\nbody\r\n",
    );
    assert_ne!(plain, with);
    for line in [
        "Reply-To: attacker@evil.test\n",
        "X-Priority: 1\n",
        "In-Reply-To: <1@x.test>\n",
        "List-Unsubscribe: <mailto:u@x.test>\n",
    ] {
        assert!(with.contains(line), "{with}");
    }
    // What differs on every send is not compared.
    let dated = format_email(
        "From: a@x.test\r\nSubject: s\r\nDate: Mon, 1 Jan 2024 00:00:00 +0000\r\nMessage-ID: <9@x>\r\nX-Mailer: m\r\n\r\nbody\r\n",
    );
    assert_eq!(plain, dated);
}
