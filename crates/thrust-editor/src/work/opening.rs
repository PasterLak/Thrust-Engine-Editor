use super::*;
use crate::saver::print_of;
use crate::versions::Versions;

pub type Materials = (Arc<Map<String, Value>>, Vec<String>);

pub struct Opened {
    pub project: Project,
    pub document: Document,
    pub seen: u64,
    pub broken: Vec<String>,
    pub versions: Versions,
    pub built: bool,
}

impl Opened {
    fn read(project: Project) -> Result<Self> {
        let (root, scene) = (&project.root, &project.scene);
        let seen = print_of(scene);
        let mut document = Document::open(scene)?;
        let (materials, broken) = Work::materials_of(root);
        document.state.materials = materials;
        Ok(Self {
            document,
            seen,
            broken,
            versions: Versions::new(root)?,
            built: crate::sdk::is_built(root, &project.slug),
            project,
        })
    }

    pub fn aside(project: Project) -> Receiver<Result<Self>> {
        let (deliver, opened) = channel();
        std::thread::spawn(move || {
            let _ = deliver.send(Self::read(project));
        });
        opened
    }
}
