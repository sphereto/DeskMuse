//! The text inside a document. Files are only opened when the user asks for something to be done with them.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

const TEXT: &[&str] = &[
    "txt", "md", "markdown", "csv", "tsv", "log", "json", "xml", "yaml", "yml", "toml", "html",
    "htm", "css", "srt", "py", "js", "ts", "tsx", "jsx", "rs", "c", "h", "cpp", "hpp", "cs",
    "java", "kt", "go", "rb", "php", "lua", "sh", "ps1", "bat", "sql", "tex",
];
const OFFICE: &[&str] = &["docx", "pptx", "odt"];

/// Nothing larger is opened.
const MOST_BYTES: u64 = 60 * 1024 * 1024;
/// How much of a plain text file, or of one part of an office file, is looked at.
const MOST_TEXT: u64 = 8 * 1024 * 1024;
/// A damaged PDF can keep the reader busy for ever.
const PDF_PATIENCE: Duration = Duration::from_secs(25);

fn ending(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Whether this is a kind of file she can read. Settings and key files (.env, .pem) are not, on purpose.
pub fn suits(path: &Path) -> bool {
    let ending = ending(path);
    let ending = ending.as_str();
    TEXT.contains(&ending) || OFFICE.contains(&ending) || ending == "pdf"
}

/// All the text in the file, tidied. The error is a sentence she can say.
pub fn text_of(path: &Path) -> Result<String, String> {
    let ending = ending(path);
    if !suits(path) {
        return Err("I can\u{2019}t read that kind of file.".into());
    }
    let size = std::fs::metadata(path)
        .map_err(|_| "I couldn\u{2019}t open it.".to_string())?
        .len();
    if size > MOST_BYTES {
        return Err("That file is too big for me.".into());
    }
    let text = if ending == "pdf" {
        pdf(path)?
    } else if OFFICE.contains(&ending.as_str()) {
        office(path, &ending)?
    } else {
        plain(&read_some(
            File::open(path).map_err(|_| "I couldn\u{2019}t open it.".to_string())?,
        )?)?
    };
    let text = clean(&text);
    if text.is_empty() {
        return Err(if ending == "pdf" {
            "I found no text in it. It may be a scan, and I can\u{2019}t read pictures.".into()
        } else {
            "There is nothing written in it.".into()
        });
    }
    Ok(text)
}

fn read_some(from: impl Read) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    from.take(MOST_TEXT)
        .read_to_end(&mut bytes)
        .map_err(|_| "I couldn\u{2019}t open it.".to_string())?;
    Ok(bytes)
}

/// UTF-8, UTF-16 with its mark (Notepad's "Unicode"), or else Western European.
fn plain(bytes: &[u8]) -> Result<String, String> {
    let wide = |order: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| order(*b))
            .collect();
        String::from_utf16_lossy(&units)
    };
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return Ok(wide(u16::from_le_bytes));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return Ok(wide(u16::from_be_bytes));
    }
    if bytes.contains(&0) {
        return Err("That isn\u{2019}t a text file inside.".into());
    }
    Ok(match std::str::from_utf8(bytes) {
        Ok(text) => text.trim_start_matches('\u{feff}').to_string(),
        // Only the last letter was cut in half by the size limit.
        Err(e) if e.error_len().is_none() && bytes.len() as u64 == MOST_TEXT => {
            String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned()
        }
        Err(_) => bytes.iter().map(|b| char::from(*b)).collect(),
    })
}

fn pdf(path: &Path) -> Result<String, String> {
    let path = path.to_path_buf();
    let (done, result) = mpsc::channel();
    // Its own thread: the reader may panic, or never finish, on a damaged file.
    std::thread::Builder::new()
        .name("pdf-reader".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let _ = done.send(pdf_extract::extract_text(&path).map_err(|e| e.to_string()));
        })
        .map_err(|e| e.to_string())?;
    match result.recv_timeout(PDF_PATIENCE) {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(why)) if why.to_lowercase().contains("crypt") || why.contains("password") => {
            Err("It\u{2019}s locked with a password.".into())
        }
        _ => Err("I couldn\u{2019}t make sense of that PDF.".into()),
    }
}

fn office(path: &Path, ending: &str) -> Result<String, String> {
    let broken = || "I couldn\u{2019}t open it. It may be damaged or locked.".to_string();
    let file = File::open(path).map_err(|_| broken())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| broken())?;
    let parts: Vec<String> = match ending {
        "docx" => vec!["word/document.xml".into()],
        "odt" => vec!["content.xml".into()],
        _ => {
            let number = |name: &str| -> Option<u32> {
                name.strip_prefix("ppt/slides/slide")?
                    .strip_suffix(".xml")?
                    .parse()
                    .ok()
            };
            let mut slides: Vec<(u32, String)> = zip
                .file_names()
                .flatten()
                .filter_map(|name| Some((number(&name)?, name.to_string())))
                .collect();
            slides.sort();
            slides.into_iter().map(|(_, name)| name).collect()
        }
    };
    let mut text = String::new();
    for part in parts {
        let inside = zip.by_name(&part).map_err(|_| broken())?;
        text.push_str(&xml_text(
            &String::from_utf8_lossy(&read_some(inside)?),
            ending != "odt",
        ));
        text.push_str("\n\n");
        if text.len() as u64 > MOST_TEXT {
            break;
        }
    }
    Ok(text)
}

/// The words in the XML of an office file. Microsoft's formats keep them in `<w:t>` or `<a:t>`; OpenDocument has them
/// anywhere (`marked` false).
fn xml_text(xml: &str, marked: bool) -> String {
    let mut out = String::new();
    let mut inside = !marked;
    for piece in xml.split('<').skip(1) {
        let Some((tag, words)) = piece.split_once('>') else {
            continue;
        };
        let name = tag
            .trim_end_matches('/')
            .split([' ', '\n', '\r', '\t'])
            .next()
            .unwrap_or("");
        match name {
            "w:t" | "a:t" => inside = !tag.ends_with('/'),
            "/w:t" | "/a:t" => inside = false,
            "/w:p" | "/a:p" | "w:br" | "a:br" | "/text:p" | "/text:h" | "text:line-break" => {
                out.push('\n');
            }
            "w:tab" | "text:tab" => out.push('\t'),
            "/w:tc" => out.push(' '),
            "text:s" => out.push(' '),
            _ => {}
        }
        if inside {
            push_decoded(&mut out, words);
        }
    }
    out
}

fn push_decoded(out: &mut String, words: &str) {
    let mut rest = words;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let Some((name, after)) = rest.split_once(';').filter(|(name, _)| name.len() <= 8) else {
            out.push('&');
            continue;
        };
        let number = |digits: &str, base| {
            u32::from_str_radix(digits, base)
                .ok()
                .and_then(char::from_u32)
        };
        let decoded = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => match name.strip_prefix("#x") {
                Some(hex) => number(hex, 16),
                None => name.strip_prefix('#').and_then(|d| number(d, 10)),
            },
        };
        out.extend(decoded);
        rest = after;
    }
    out.push_str(rest);
}

/// Without control characters, trailing spaces and long gaps, which would only cost money.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut empty = 0;
    for line in text.lines() {
        let line: String = line
            .chars()
            .map(|c| if c == '\t' { ' ' } else { c })
            .filter(|c| !c.is_control())
            .collect();
        let line = line.trim_end();
        empty = if line.trim().is_empty() { empty + 1 } else { 0 };
        if empty < 2 {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().to_string()
}

/// The first `most` bytes at most, cut between words, and whether anything was left out.
pub fn beginning(text: &str, most: usize) -> (&str, bool) {
    if text.len() <= most {
        return (text, false);
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let cut = text[..end].rfind(char::is_whitespace).unwrap_or(end);
    // A text without spaces (Chinese, Japanese) is cut where the limit falls.
    let cut = if cut < end / 2 { end } else { cut };
    (&text[..cut], true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("deskmuse-read-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn zipped(path: &Path, parts: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, body) in parts {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn plain_text_in_its_usual_forms() {
        assert_eq!(plain("\u{feff}h\u{e9}".as_bytes()).unwrap(), "h\u{e9}");
        assert_eq!(plain(&[0xFF, 0xFE, b'h', 0, b'i', 0]).unwrap(), "hi");
        assert_eq!(plain(&[b'h', 0xE9]).unwrap(), "h\u{e9}");
        assert!(plain(&[b'M', b'Z', 0, 1]).is_err());
        assert_eq!(clean("a\t b  \r\n\r\n\n\n c\u{7}"), "a  b\n\n c");
    }

    #[test]
    fn office_files() {
        let dir = folder("office");
        let word = dir.join("a.docx");
        zipped(
            &word,
            &[(
                "word/document.xml",
                "<?xml?><w:document><w:p><w:pPr/><w:r><w:t xml:space=\"preserve\">Rent &amp; </w:t></w:r>\
                 <w:r><w:t>food</w:t></w:r></w:p><w:p><w:r><w:t>Caf&#233;</w:t></w:r></w:p></w:document>",
            )],
        );
        assert_eq!(text_of(&word).unwrap(), "Rent & food\nCaf\u{e9}");
        let slides = dir.join("a.pptx");
        zipped(
            &slides,
            &[
                ("ppt/slides/slide10.xml", "<a:p><a:t>last</a:t></a:p>"),
                ("ppt/slides/slide2.xml", "<a:p><a:t>first</a:t></a:p>"),
            ],
        );
        assert_eq!(text_of(&slides).unwrap(), "first\n\nlast");
        let not_word = dir.join("b.docx");
        std::fs::write(&not_word, "hello").unwrap();
        assert!(text_of(&not_word).unwrap_err().contains("damaged"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_pdf_is_refused_politely() {
        let dir = folder("pdf");
        let path = dir.join("x.pdf");
        std::fs::write(&path, b"%PDF-1.4\nnonsense").unwrap();
        assert!(text_of(&path).unwrap_err().contains("PDF"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_real_pdf_is_read() {
        // Offsets are worked out here, so the file is a proper one.
        let stream = "BT /F1 12 Tf 72 700 Td (Hello from a page) Tj ET";
        let objects = [
            "<</Type/Catalog/Pages 2 0 R>>".to_string(),
            "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_string(),
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>"
                .to_string(),
            format!("<</Length {}>>stream\n{stream}\nendstream", stream.len()),
            "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".to_string(),
        ];
        let mut file = String::from("%PDF-1.4\n");
        let mut table = String::from("xref\n0 6\n0000000000 65535 f \n");
        for (i, object) in objects.iter().enumerate() {
            table.push_str(&format!("{:010} 00000 n \n", file.len()));
            file.push_str(&format!("{} 0 obj\n{object}\nendobj\n", i + 1));
        }
        let start = file.len();
        file.push_str(&format!(
            "{table}trailer<</Size 6/Root 1 0 R>>\nstartxref\n{start}\n%%EOF"
        ));
        let dir = folder("realpdf");
        let path = dir.join("x.pdf");
        std::fs::write(&path, file).unwrap();
        assert_eq!(text_of(&path).unwrap(), "Hello from a page");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn long_texts_are_cut_between_words() {
        assert_eq!(beginning("one two three", 9), ("one two", true));
        assert_eq!(beginning("one", 9), ("one", false));
        assert_eq!(
            beginning("\u{65e5}\u{672c}\u{8a9e}", 7),
            ("\u{65e5}\u{672c}", true)
        );
        assert!(!suits(Path::new(".env")) && !suits(Path::new("id.pem")));
    }
}
