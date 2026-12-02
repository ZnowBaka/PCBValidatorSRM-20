mod parser;
use anyhow::Error;

use crate::parser::gerber::{grb_parse, interpret};

pub mod zip_reader;
mod svg;

fn main() -> Result<(), Error> {
    let docs = grb_parse(r"/Users/iouhase/Documents/PCBValidatorSRM-20/InkShakerElictrical_v5_Manufacturing_Output_reworked_smaller.zip".to_string()).unwrap();
    let mut items = Vec::new();
    for doc in docs {
        items.push(interpret(&doc).map_err(Error::msg)?);
    }

    svg::write_svg("debug.svg", &[
        ("#b87333", items[1].as_slice()),
        ("#b87333", items[2].as_slice()),
        ("#0066cc", items[0].as_slice()),
        ("#0066cc", items[3].as_slice()),
    ])?;
    Ok(())
}
