use crate::translator::rml_commands::*;


#[derive(Debug, Clone)]
pub struct DoublePos {
    pub x: Steps,
    pub y: Steps,
}

impl DoublePos {
    pub fn new(path: &[f64; 2]) -> Self {
        Self {
            x: Steps::from_mm(path[0]),
            y: Steps::from_mm(path[1]),
        }
    }
}

//pub fn convert_to_cmds(posMap: Vec<DoublePos>) -> Result<Vec<Cmd>, String>{
  //  let mappedCommands: Vec<Cmd> = Vec::new();
    
    //  Ok();

    //Err(format!(""));
//}

