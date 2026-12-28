use crate::resource;

#[derive(Clone, PartialEq, Debug)]
pub struct Photo {
    pub frozen: bool,
    pub clean: bool,
    pub shoot: bool,
    pub enough: u32,
    pub name: String,
    pub notes: String,
    pub samples: u32,
    pub taken: u32,
    pub saved: String,
    pub trouble: String,
}
resource!(Photo {
    frozen: false,
    clean: false,
    shoot: false,
    enough: 128,
    name: String::from("photo"),
    notes: String::new(),
    samples: 0,
    taken: 0,
    saved: String::new(),
    trouble: String::new(),
});
