use std::sync::LazyLock;

use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Array, Bytes, Datetime, Dict, Duration, Value as Typed};
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_pdf::PdfOptions;

use crate::Fail;

/// The workspace's letterhead at the head of every PDF: its image, if any, the company's name and its address lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letterhead {
    pub image: Option<Vec<u8>>,
    pub name: String,
    pub address: Vec<String>,
}

const HEAD: &str = r#"#set document(date: none, author: sys.inputs.letterhead.name)
#set page(paper: "a4", margin: 2cm)
#set text(font: ("Noto Sans", "Noto Sans Thai"), size: 10pt)
#let letterhead = sys.inputs.letterhead
#let data = json(bytes(sys.inputs.data))
#let named = [#text(size: 14pt, weight: "bold", letterhead.name)#for line in letterhead.address [ \ #line]]
#if letterhead.image == none { named } else {
  grid(columns: (auto, 1fr), column-gutter: 12pt, align: horizon, image(letterhead.image, height: 2cm), named)
}
#line(length: 100%, stroke: 0.5pt)
"#;

static FONTS: LazyLock<Vec<Font>> = LazyLock::new(|| {
    [
        include_bytes!("../fonts/NotoSans-Regular.ttf").as_slice(),
        include_bytes!("../fonts/NotoSans-Bold.ttf"),
        include_bytes!("../fonts/NotoSansThai-Regular.ttf"),
        include_bytes!("../fonts/NotoSansThai-Bold.ttf"),
    ]
    .into_iter()
    .filter_map(|data| Font::new(Bytes::new(data), 0))
    .collect()
});

static BOOK: LazyLock<LazyHash<FontBook>> = LazyLock::new(|| LazyHash::new(FontBook::from_fonts(FONTS.iter())));

struct Sheet {
    library: LazyHash<Library>,
    source: Source,
}

impl World for Sheet {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &BOOK
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, _: FileId) -> FileResult<Bytes> {
        Err(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.get(index).cloned()
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

/// Renders a print template, typst markup that reads its JSON data as `data`, to PDF bytes under the letterhead; the same template, data and letterhead give the same bytes.
pub fn pdf(template: &str, data: &str, letterhead: &Letterhead) -> Result<Vec<u8>, Fail> {
    let address: Array = letterhead
        .address
        .iter()
        .map(|line| Typed::Str(line.as_str().into()))
        .collect();
    let image = letterhead
        .image
        .clone()
        .map_or(Typed::None, |image| Typed::Bytes(Bytes::new(image)));
    let head: Dict = [
        ("name".into(), Typed::Str(letterhead.name.as_str().into())),
        ("address".into(), Typed::Array(address)),
        ("image".into(), image),
    ]
    .into_iter()
    .collect();
    let inputs: Dict = [
        ("data".into(), Typed::Str(data.into())),
        ("letterhead".into(), Typed::Dict(head)),
    ]
    .into_iter()
    .collect();
    let sheet = Sheet {
        library: LazyHash::new(Library::builder().with_inputs(inputs).build()),
        source: Source::detached(format!("{HEAD}{template}")),
    };
    let document = typst::compile(&sheet).output.map_err(|errors| failed(&errors))?;
    typst_pdf::pdf(&document, &PdfOptions::default()).map_err(|errors| failed(&errors))
}

fn failed(errors: &[SourceDiagnostic]) -> Fail {
    let messages: Vec<&str> = errors.iter().map(|error| error.message.as_str()).collect();
    Fail::Invalid(format!("the print did not render: {}", messages.join("; ")))
}

/// What a field of a print's data is: text, an image file, or a list of items with fields of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Text,
    Image,
    List(&'static [(&'static str, Shape)]),
}
