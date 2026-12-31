use super::*;
use crate::choices::ArchiveAction;

pub(super) fn run(batch: &Batch, job: &Job) -> Result<(), String> {
    let fmt = &batch.fmt;
    let archive_niveau = batch.archive_niveau;
    let archive_action = &batch.archive_action;
    let archive_password = &batch.archive_password;
    let selection = &batch.selection;
    let removals = &batch.removals;
    let additions = &batch.additions;
    let volume_size = batch.volume_size;
    let grouped = &batch.grouped;
    let listing = &batch.listing;
    let input = job.input;
    let output = job.output;
    let testing = job.testing;

    let done = match archive_action {
        ArchiveAction::Extract => {
            log_info(&format!(
                "Archive: extraction | {:?} -> {:?}",
                input, output
            ));
            let password = archive_password.as_deref();
            match &selection {
                Some((path, wanted)) if *path == input => {
                    modules::archive::extraire_selection(input, output, password, wanted)
                }
                _ => modules::archive::extraire_avec(input, output, password),
            }
        }
        ArchiveAction::Modify => {
            let nothing = std::collections::HashSet::new();
            let removed = match &removals {
                Some((path, removed)) if *path == input => removed,
                _ => &nothing,
            };
            modules::archive::modifier(
                input,
                removed,
                additions,
                archive_niveau,
                archive_password.as_deref(),
            )
            .inspect(|()| {
                // The listed content is no longer what the archive holds.
                *listing.lock().unwrap_or_else(|e| e.into_inner()) = None;
            })
        }
        ArchiveAction::Test => modules::archive::tester(input, archive_password.as_deref())
            .map_err(|e| format!("Archive test failed: {e}")),
        ArchiveAction::Convert => {
            log_info(&format!("Archive: convert fmt={} | {:?}", fmt, input));
            modules::archive::convertir_avec(input, output, fmt, archive_password.as_deref())
        }
        // "compress", and "multi" where input is a subfolder
        _ => {
            log_info(&format!(
                "Archive: compression fmt={} level={} | {:?} -> {:?}",
                fmt, archive_niveau, input, output
            ));
            let inputs = grouped.clone().unwrap_or_else(|| vec![input.to_path_buf()]);
            modules::archive::compresser_en_volumes(
                &inputs,
                output,
                fmt,
                archive_niveau,
                archive_password.as_deref(),
                volume_size,
            )
        }
    };
    done.inspect_err(|_| {
        if !testing {
            // A cancelled extraction leaves half of the files in its new folder.
            if modules::progress::cancelled() && output.is_dir() {
                let _ = std::fs::remove_dir_all(output);
            }
            modules::archive::liberer(output);
        }
    })
}
