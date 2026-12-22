use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::sync::Arc;

use super::attached::{self, Attached};
use super::catalog::Catalog;
use super::configured_repos::ConfiguredRepos;
use super::installed::{self, Installed};
use super::machine::{self, Machine};
use super::microcode;
use super::nvidia;
use super::out_of_tree;
use super::places::Places;
use super::repo_packages::RepoPackages;
use super::trial_file::TrialState;
use crate::modules::about::hardware;
use crate::util::fingerprint_readers::KnownReaders;
use crate::util::pci;

#[derive(Debug, Default)]
pub(super) struct Loaded {
    pub(super) nvidia: bool,
    pub(super) nvidia_version: Option<String>,
    pub(super) wl: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Kept {
    pub(super) known_readers: Option<Arc<KnownReaders>>,
    pub(super) repos: Option<Arc<ConfiguredRepos>>,
    pub(super) repo: Option<Arc<RepoPackages>>,
}

#[derive(Debug)]
pub(super) struct Facts {
    pub(super) machine: Machine,
    pub(super) installed: Installed,
    pub(super) trial: TrialState,
    pub(super) loaded: Loaded,
    pub(super) names: HashMap<String, String>,
    pub(super) wl_devices: HashSet<String>,
    pub(super) missing_firmware: HashSet<String>,
    pub(super) online: bool,
    pub(super) catalog: Catalog,
    pub(super) attached: Vec<Attached>,
    pub(super) known_readers: Arc<KnownReaders>,
    pub(super) repo: Arc<RepoPackages>,
    repos: Option<Arc<ConfiguredRepos>>,
}

impl Facts {
    #[must_use]
    pub(super) fn read(
        places: &Places,
        online: bool,
        missing_firmware: HashSet<String>,
        kept: Kept,
    ) -> Facts {
        let machine = Machine::read(places);
        let catalog = Catalog::read(places.catalogs());
        let attached = attached::catalog_matches(&places.system("/"), &catalog, &machine.functions);
        let catalog_packages = catalog_packages(&catalog, &attached);
        let installed = installed::read(&places.pacman_local(), |name| {
            nvidia::wanted(name)
                || out_of_tree::WL_PACKAGES.carrying_the_module.contains(&name)
                || microcode::wanted(name)
                || catalog_packages.contains(name)
        });
        let repos = if catalog_packages.is_empty() {
            kept.repos
        } else {
            Some(places.repos(kept.repos))
        };
        let repo_names = repos.as_deref().map(|repos| repos.names.as_slice());
        let repo = RepoPackages::read(
            &places.pacman_sync(),
            repo_names.unwrap_or_default(),
            catalog_packages,
            kept.repo,
        );
        Facts {
            known_readers: KnownReaders::read(&places.system("/"), kept.known_readers),
            repo,
            repos,
            names: pci_names(places, &machine),
            wl_devices: wl_devices(places, &machine),
            catalog,
            attached,
            installed,
            trial: TrialState::read(&places.state_folder()),
            loaded: Loaded {
                nvidia: machine::module_loaded(places, nvidia::MODULE),
                nvidia_version: machine::module_version(places, nvidia::MODULE),
                wl: machine::module_loaded(places, out_of_tree::WL_MODULE),
            },
            missing_firmware,
            online,
            machine,
        }
    }

    #[must_use]
    pub(super) fn kept(&self) -> Kept {
        Kept {
            known_readers: Some(Arc::clone(&self.known_readers)),
            repos: self.repos.as_ref().map(Arc::clone),
            repo: Some(Arc::clone(&self.repo)),
        }
    }

    #[must_use]
    pub(super) fn cpu_name(&self) -> String {
        hardware::without_trademarks(&self.machine.cpu_model)
    }

    #[must_use]
    pub(super) fn trial_bound(&self) -> bool {
        self.trial.bound(|address| {
            self.machine
                .functions
                .iter()
                .find(|function| function.address == address)
                .and_then(|function| function.driver.clone())
        })
    }
}

fn catalog_packages(catalog: &Catalog, attached: &[Attached]) -> BTreeSet<String> {
    attached
        .iter()
        .filter_map(|attached| catalog.entry_for(&attached.id))
        .flat_map(|entry| entry.driver.packages.iter().chain(&entry.driver.replaces))
        .cloned()
        .collect()
}

fn pci_names(places: &Places, machine: &Machine) -> HashMap<String, String> {
    let pci_names = fs::read_to_string(places.system(pci::NAMES)).unwrap_or_default();
    machine
        .functions
        .iter()
        .filter_map(|function| {
            let name = function.id.name_in(&pci_names)?;
            Some((
                function.address.clone(),
                hardware::marketing_name(&name).to_string(),
            ))
        })
        .collect()
}

fn wl_devices(places: &Places, machine: &Machine) -> HashSet<String> {
    machine
        .functions
        .iter()
        .filter(|function| {
            out_of_tree::wl_drives(function, || {
                machine::modules_alias(places, &machine.running_release)
            })
        })
        .map(|function| function.address.clone())
        .collect()
}
