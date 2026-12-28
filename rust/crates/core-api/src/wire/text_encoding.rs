//! The encodings of text files (ADR-0051).

use fdash_contracts::TextEncodingDto;
use fdash_encodings::TextEncoding;

pub fn text_encoding_to_dto(encoding: TextEncoding) -> TextEncodingDto {
    match encoding {
        TextEncoding::Utf8 => TextEncodingDto::Utf8,
        TextEncoding::Windows1250 => TextEncodingDto::Windows1250,
        TextEncoding::Iso88592 => TextEncodingDto::Iso88592,
        TextEncoding::Windows1252 => TextEncodingDto::Windows1252,
        TextEncoding::Utf16Le => TextEncodingDto::Utf16le,
        TextEncoding::Utf16Be => TextEncodingDto::Utf16be,
    }
}

pub fn text_encoding_from_dto(encoding: TextEncodingDto) -> TextEncoding {
    match encoding {
        TextEncodingDto::Utf8 => TextEncoding::Utf8,
        TextEncodingDto::Windows1250 => TextEncoding::Windows1250,
        TextEncodingDto::Iso88592 => TextEncoding::Iso88592,
        TextEncodingDto::Windows1252 => TextEncoding::Windows1252,
        TextEncodingDto::Utf16le => TextEncoding::Utf16Le,
        TextEncodingDto::Utf16be => TextEncoding::Utf16Be,
    }
}
