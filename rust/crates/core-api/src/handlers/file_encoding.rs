//! The route that says how the bytes of a text file are read.

use fdash_contracts::{FileEncoding, FileEncodingQuery};
use fdash_domain::{DomainError, DomainErrorCode};

use super::Handled;
use crate::dispatch::{Context, Input, Reply};
use crate::mapping::path_from_query;
use crate::wire::{text_encoding_from_dto, text_encoding_to_dto};

/// How a file is read, with the letters of an encoding of one byte.
pub(super) async fn file_encoding(api: &Context, mut input: Input) -> Handled {
    let query: FileEncodingQuery = input.query()?;
    let path = path_from_query(&query.path)?;
    let byte = query.byte.as_deref().map(str::parse).transpose();
    let byte = byte.map_err(|_| {
        let message = "A place in a file is a number";
        DomainError::new(DomainErrorCode::ValidationError, message)
    })?;
    let find = &api.use_cases.find_file_encoding;
    let (byte, chosen) = (
        byte.unwrap_or(0),
        query.encoding.map(text_encoding_from_dto),
    );
    let found = find.execute(input.caller()?, &query.plugin, &path, byte, chosen);
    let encoding = found.await?;
    let upper = encoding
        .upper()
        .map(|upper| String::from_iter(upper).into());
    Ok(Reply::new(FileEncoding {
        encoding: text_encoding_to_dto(encoding),
        upper,
    }))
}
