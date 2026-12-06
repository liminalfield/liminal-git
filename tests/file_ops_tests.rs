mod common;

#[cfg(test)]
mod file_ops_tests {
    use crate::common::*;
    use git2::{Repository, Signature};

    fn create_test_repo_with_history() -> (TempDir, String) {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().to_string_lossy().to_string();

        // Initialize repository
        init_repository_impl(&path).unwrap();

        // Create initial file and commit
        let file1 = temp_dir.path().join("file1.txt");
        fs::write(&file1, "Initial content").unwrap();
        commit_file_impl(
            &path,
            &file1.to_string_lossy(),
            "Initial commit",
            "Test User",
            "test@example.com",
            None,
        )
        .unwrap();

        // Modify file and commit again
        fs::write(&file1, "Modified content").unwrap();
        commit_file_impl(
            &path,
            &file1.to_string_lossy(),
            "Second commit",
            "Test User",
            "test@example.com",
            None,
        )
        .unwrap();

        // Create second file and commit
        let file2 = temp_dir.path().join("file2.txt");
        fs::write(&file2, "Second file content").unwrap();
        commit_file_impl(
            &path,
            &file2.to_string_lossy(),
            "Third commit",
            "Test User",
            "test@example.com",
            None,
        )
        .unwrap();

        (temp_dir, path)
    }

    fn commit_impl(
        repo: &Repository,
        message: &str,
        name: &str,
        email: &str,
    ) -> Result<git2::Oid, Box<dyn std::error::Error>> {
        let signature = Signature::now(name, email)?;
        let mut index = repo.index()?;
        let tree_id = index.write_tree()?;
        let tree = repo.find_tree(tree_id)?;

        // Check if we have any changes by comparing with HEAD
        let head = repo.head();
        if let Ok(head_ref) = head {
            let parent_commit = repo.find_commit(head_ref.target().unwrap())?;
            let head_tree = parent_commit.tree()?;

            // Compare current tree with HEAD tree
            if tree.id() == head_tree.id() {
                return Err("No changes to commit".into());
            }

            let commit_id = repo.commit(
                Some("HEAD"),
                &signature,
                &signature,
                message,
                &tree,
                &[&parent_commit],
            )?;
            Ok(commit_id)
        } else {
            // First commit - check if index has any entries
            if index.is_empty() {
                return Err("No changes to commit".into());
            }

            let commit_id =
                repo.commit(Some("HEAD"), &signature, &signature, message, &tree, &[])?;
            Ok(commit_id)
        }
    }

    #[test]
    fn test_commit_file_impl_success() {
        let test_repo = TestRepo::new().unwrap();
        test_repo.add_file("test.txt", SAMPLE_FILE_CONTENT).unwrap();

        let result = commit_file_impl(
            test_repo.path_str(),
            "test.txt",
            INITIAL_COMMIT_MSG,
            TEST_USER_NAME,
            TEST_USER_EMAIL,
            None,
        );

        assert_result_is_ok(&result);
        let commit_hash = result.unwrap();
        assert_valid_commit_hash(&commit_hash);

        // Verify repository is clean after commit
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(status.is_clean);
    }

    #[test]
    fn test_commit_file_impl_nonexistent_file() {
        let test_repo = TestRepo::new().unwrap();

        let result = commit_file_impl(
            test_repo.path_str(),
            "nonexistent.txt",
            INITIAL_COMMIT_MSG,
            TEST_USER_NAME,
            TEST_USER_EMAIL,
            None,
        );

        assert_result_is_error(&result);
    }

    #[test]
    fn test_commit_file_impl_no_changes() {
        let test_repo = TestRepo::new().unwrap();

        // Create and commit a file
        test_repo
            .add_and_commit("test.txt", "content", "Initial commit")
            .unwrap();

        // Try to commit the same file again without changes
        let result = commit_file_impl(
            test_repo.path_str(),
            "test.txt",
            "Another commit",
            "Test User",
            "test@example.com",
            None,
        );

        // Assert the variant, not the prose. This matched on "No changes"
        // until the duplicate error modules were unified and the message
        // became "Nothing to commit" — and nothing noticed, because this
        // target had not compiled since.
        assert!(
            matches!(result, Err(GitError::NothingToCommit)),
            "got {result:?}"
        );
    }

    #[test]
    fn test_commit_files_impl_success() {
        let test_repo = TestRepo::new().unwrap();

        test_repo.add_file("file1.txt", "content1").unwrap();
        test_repo.add_file("file2.txt", "content2").unwrap();

        let files = vec!["file1.txt".to_string(), "file2.txt".to_string()];
        let result = commit_files_impl(
            test_repo.path_str(),
            &files,
            "Multi-file commit",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(result.is_ok());
        let commit_hash = result.unwrap();
        assert!(!commit_hash.is_empty());

        // Verify repository is clean after commit
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(status.is_clean);
    }

    #[test]
    fn test_commit_files_impl_mixed_existing_and_new() {
        let test_repo = TestRepo::new().unwrap();

        // Create initial commit
        test_repo
            .add_and_commit("existing.txt", "initial", "Initial commit")
            .unwrap();

        // Modify existing file and add new file
        test_repo.add_file("existing.txt", "modified").unwrap();
        test_repo.add_file("new.txt", "new content").unwrap();

        let files = vec!["existing.txt".to_string(), "new.txt".to_string()];
        let result = commit_files_impl(
            test_repo.path_str(),
            &files,
            "Update existing and add new",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(result.is_ok());

        // Verify repository is clean after commit
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(status.is_clean);
    }

    #[test]
    fn test_commit_impl_with_parent() {
        let test_repo = TestRepo::new().unwrap();

        // Create initial commit
        test_repo
            .add_and_commit("first.txt", "first", "First commit")
            .unwrap();

        // Stage a new file
        test_repo.add_file("second.txt", "second").unwrap();
        test_repo.stage_file("second.txt").unwrap();

        let result = commit_impl(
            &test_repo.repo,
            "Second commit",
            "Test User",
            "test@example.com",
        );
        assert!(result.is_ok());

        // Verify we now have 2 commits
        let mut revwalk = test_repo.repo.revwalk().unwrap();
        revwalk.push_head().unwrap();
        let commits: Vec<_> = revwalk.collect();
        assert_eq!(commits.len(), 2);
    }

    #[test]
    fn test_commit_impl_no_staged_changes() {
        let test_repo = TestRepo::new().unwrap();

        // Create initial commit
        test_repo
            .add_and_commit("first.txt", "first", "First commit")
            .unwrap();

        // Try to commit without any staged changes
        let result = commit_impl(
            &test_repo.repo,
            "Empty commit",
            "Test User",
            "test@example.com",
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("No changes"));
    }

    #[test]
    fn test_large_file_operations() {
        let test_repo = TestRepo::new().unwrap();

        // Create a large file (1MB)
        let large_content = "a".repeat(1024 * 1024);
        test_repo.add_file("large.txt", &large_content).unwrap();

        // Stage and commit the large file
        let result = commit_file_impl(
            test_repo.path_str(),
            "large.txt",
            "Add large file",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(result.is_ok());

        // Verify repository is clean
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(status.is_clean);
    }

    #[test]
    fn test_binary_file_operations() {
        let test_repo = TestRepo::new().unwrap();

        // Create a binary file
        let binary_content = vec![0x00, 0x01, 0x02, 0xFF, 0xFE, 0xFD];
        let binary_path = test_repo.path.join("binary.dat");
        fs::write(&binary_path, &binary_content).unwrap();

        // Stage and commit the binary file
        let result = commit_file_impl(
            test_repo.path_str(),
            "binary.dat",
            "Add binary file",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(result.is_ok());

        // Verify repository is clean
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(status.is_clean);
    }

    #[test]
    fn test_unicode_file_names() {
        let test_repo = TestRepo::new().unwrap();

        // Create files with Unicode names
        test_repo.add_file("测试.txt", "Chinese filename").unwrap();
        test_repo.add_file("файл.txt", "Russian filename").unwrap();
        test_repo.add_file("🦀_rust.rs", "Emoji filename").unwrap();

        let files = vec![
            "测试.txt".to_string(),
            "файл.txt".to_string(),
            "🦀_rust.rs".to_string(),
        ];

        let result = commit_files_impl(
            test_repo.path_str(),
            &files,
            "Add unicode files",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(result.is_ok());

        // Verify repository is clean
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(status.is_clean);
    }

    #[test]
    fn test_nested_directory_operations() {
        let test_repo = TestRepo::new().unwrap();

        // Create files in nested directories
        test_repo
            .add_file("deep/nested/path/file.txt", "nested content")
            .unwrap();
        test_repo
            .add_file("another/deep/structure/test.rs", "rust content")
            .unwrap();

        let files = vec![
            "deep/nested/path/file.txt".to_string(),
            "another/deep/structure/test.rs".to_string(),
        ];

        let result = commit_files_impl(
            test_repo.path_str(),
            &files,
            "Add nested files",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(result.is_ok());

        // Verify all files are tracked
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(status.is_clean);
    }

    #[test]
    fn test_performance_many_files() {
        let test_repo = TestRepo::new().unwrap();

        // Create many small files
        let file_count = 100;
        let mut files = Vec::new();

        for i in 0..file_count {
            let filename = format!("file_{:03}.txt", i);
            test_repo
                .add_file(&filename, &format!("Content for file {}", i))
                .unwrap();
            files.push(filename);
        }

        let start = std::time::Instant::now();
        let result = commit_files_impl(
            test_repo.path_str(),
            &files,
            "Add many files",
            "Test User",
            "test@example.com",
            None,
        );
        let duration = start.elapsed();

        assert!(result.is_ok());
        assert!(duration < std::time::Duration::from_secs(5)); // Should complete in reasonable time

        // Verify all files are committed
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(status.is_clean);
    }

    #[test]
    fn test_stage_file_impl_success() {
        let test_repo = TestRepo::new().unwrap();
        test_repo.add_file("test.txt", "content").unwrap();

        let result = stage_file_impl(test_repo.path_str(), "test.txt");
        assert!(result.is_ok());
        assert!(result.unwrap());

        // Verify file is staged
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert_eq!(status.staged_files.len(), 1);
        assert_eq!(status.staged_files[0].path, "test.txt");
    }

    #[test]
    fn test_stage_file_impl_nonexistent_file() {
        let test_repo = TestRepo::new().unwrap();
        let result = stage_file_impl(test_repo.path_str(), "nonexistent.txt");
        assert!(result.is_err());
    }

    #[test]
    fn test_stage_file_impl_invalid_repo() {
        let temp_dir = TempDir::new().unwrap();
        let result = stage_file_impl(temp_dir.path().to_str().unwrap(), "test.txt");
        assert!(result.is_err());
    }

    #[test]
    fn test_unstage_file_impl_success() {
        let test_repo = TestRepo::new().unwrap();

        // Create and commit initial file
        test_repo
            .add_and_commit("test.txt", "initial content", "Initial commit")
            .unwrap();

        // Modify and stage the file
        test_repo.add_file("test.txt", "modified content").unwrap();
        test_repo.stage_file("test.txt").unwrap();

        // Verify it's staged
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert_eq!(status.staged_files.len(), 1);

        // Unstage it
        let result = unstage_file_impl(test_repo.path_str(), "test.txt");
        assert!(result.is_ok());
        assert!(result.unwrap());

        // Verify it's no longer staged but still modified
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert_eq!(status.staged_files.len(), 0);
        assert_eq!(status.modified_files.len(), 1);
    }

    #[test]
    fn test_unstage_file_impl_invalid_repo() {
        let temp_dir = TempDir::new().unwrap();
        let result = unstage_file_impl(temp_dir.path().to_str().unwrap(), "test.txt");
        assert!(result.is_err());
    }

    #[test]
    fn test_get_staged_files_impl_empty() {
        let test_repo = TestRepo::new().unwrap();
        let result = get_staged_files_impl(test_repo.path_str()).unwrap();
        assert_eq!(result.len(), 0);
    }

    #[test]
    fn test_get_staged_files_impl_with_files() {
        let test_repo = TestRepo::new().unwrap();

        // Add and stage multiple files
        test_repo.add_file("file1.txt", "content1").unwrap();
        test_repo.add_file("file2.txt", "content2").unwrap();
        test_repo.stage_file("file1.txt").unwrap();
        test_repo.stage_file("file2.txt").unwrap();

        let result = get_staged_files_impl(test_repo.path_str()).unwrap();
        assert_eq!(result.len(), 2);
        assert!(result.contains(&"file1.txt".to_string()));
        assert!(result.contains(&"file2.txt".to_string()));
    }

    /// Find a commit by its message.
    ///
    /// These tests used to index into the history — `commits[1]` with the
    /// comment "Initial commit (oldest)", though the fixture makes three
    /// commits, so the oldest is at index 2. Looking it up by message says
    /// what is meant and does not depend on the ordering the API returns.
    fn commit_hash_by_message(path: &str, message: &str) -> String {
        let history = get_commit_history_impl(path, None, None).unwrap();
        history
            .commits
            .iter()
            .find(|c| c.message.trim() == message)
            .unwrap_or_else(|| panic!("no commit with message {message:?}"))
            .hash
            .clone()
    }

    #[test]
    fn test_restore_file_from_commit_impl() {
        let (temp_dir, path) = create_test_repo_with_history();
        let initial = commit_hash_by_message(&path, "Initial commit");

        // file1.txt matches HEAD here, so restoring an older revision of it
        // destroys no uncommitted work and the guard below does not fire.
        let file_path = temp_dir.path().join("file1.txt");
        let restored = restore_file_from_commit_impl(&path, "file1.txt", &initial, false)
            .expect("restoring over a clean working file should succeed");
        assert!(restored);

        // Verify file was restored
        let restored_content = fs::read_to_string(&file_path).unwrap();
        assert_eq!(restored_content, "Initial content");
    }

    /// Restoring must not silently destroy work in the working tree.
    ///
    /// Nothing covered this guard, which is why the test above could sit
    /// broken: it modified the file first and then expected the restore to
    /// succeed, which is exactly the case the guard now refuses.
    ///
    /// `force` is how a caller says "discard my changes and restore" out
    /// loud; the default refuses, which is what this pins.
    #[test]
    fn test_restore_file_from_commit_impl_refuses_to_discard_uncommitted_changes() {
        let (temp_dir, path) = create_test_repo_with_history();
        let initial = commit_hash_by_message(&path, "Initial commit");

        let file_path = temp_dir.path().join("file1.txt");
        fs::write(&file_path, "Unsaved work").unwrap();

        let result = restore_file_from_commit_impl(&path, "file1.txt", &initial, false);
        assert!(
            matches!(result, Err(GitError::UnstagedChangesWouldBeLost { .. })),
            "expected the guard to fire, got {result:?}"
        );

        // The refusal must leave the working file exactly as it was.
        assert_eq!(fs::read_to_string(&file_path).unwrap(), "Unsaved work");
    }

    /// The state restore exists for.
    ///
    /// A write sequence that dies partway leaves a half-written file in the
    /// working tree. Putting the bytes back is the recovery, and the default
    /// guard refuses it precisely because the write died. `force` is the
    /// deliberate override.
    #[test]
    fn test_restore_file_from_commit_impl_force_overwrites_uncommitted_changes() {
        let (temp_dir, path) = create_test_repo_with_history();
        let initial = commit_hash_by_message(&path, "Initial commit");

        let file_path = temp_dir.path().join("file1.txt");
        fs::write(&file_path, "half-written garbage").unwrap();

        let restored = restore_file_from_commit_impl(&path, "file1.txt", &initial, true)
            .expect("force must restore over a dirty working file");

        assert!(restored);
        assert_eq!(fs::read_to_string(&file_path).unwrap(), "Initial content");
    }

    /// The other half of the guard: a path in the working tree that HEAD has
    /// never heard of. Untracked work is still work, so the default refuses
    /// it too, and force still overrides.
    #[test]
    fn test_restore_file_from_commit_impl_force_overwrites_an_untracked_file() {
        let (temp_dir, path) = create_test_repo_with_history();
        let initial = commit_hash_by_message(&path, "Initial commit");

        // file2.txt arrives after the initial commit, so at `initial` it does
        // not exist. Delete it, restore an older commit that lacks it...
        let deleted = temp_dir.path().join("file1.txt");
        fs::remove_file(&deleted).unwrap();
        fs::write(&deleted, "untracked replacement").unwrap();

        let refused = restore_file_from_commit_impl(&path, "file1.txt", &initial, false);
        assert!(
            matches!(refused, Err(GitError::UnstagedChangesWouldBeLost { .. })),
            "expected the guard to fire, got {refused:?}"
        );

        restore_file_from_commit_impl(&path, "file1.txt", &initial, true)
            .expect("force must overwrite");
        assert_eq!(fs::read_to_string(&deleted).unwrap(), "Initial content");
    }

    /// Force overrides the guard, not the rest of the operation. A path that
    /// is not in the commit is still FILE_NOT_FOUND, and nothing on disk
    /// moves.
    #[test]
    fn test_restore_file_from_commit_impl_force_still_requires_the_path_in_the_commit() {
        let (temp_dir, path) = create_test_repo_with_history();
        let initial = commit_hash_by_message(&path, "Initial commit");

        let stray = temp_dir.path().join("stray.txt");
        fs::write(&stray, "not in any commit").unwrap();

        let result = restore_file_from_commit_impl(&path, "stray.txt", &initial, true);

        assert!(
            matches!(result, Err(GitError::FileNotFound { .. })),
            "expected FileNotFound, got {result:?}"
        );
        assert_eq!(fs::read_to_string(&stray).unwrap(), "not in any commit");
    }

    #[test]
    fn test_restore_nonexistent_file() {
        let (_temp_dir, path) = create_test_repo_with_history();

        let history = get_commit_history_impl(&path, None, None).unwrap();
        let commit_hash = &history.commits[0].hash;

        let result = restore_file_from_commit_impl(&path, "nonexistent.txt", commit_hash, false);
        assert!(result.is_err());
    }

    // ===== Staging deletions, and the all-or-nothing guarantee =====
    //
    // commitFile and commitFiles both stage what is on disk. A tracked path
    // that is no longer on disk is a deletion, which is the state on disk
    // just as much as an edit is. Before this, both refused such a path with
    // an opaque add_path failure, so "delete one file and update another"
    // could not be one commit through either operation.

    /// A repository holding two committed files, returned with its path.
    fn create_repo_with_two_files() -> (TempDir, String) {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().to_string_lossy().to_string();
        init_repository_impl(&path).unwrap();

        let a = temp_dir.path().join("a.txt");
        let b = temp_dir.path().join("b.txt");
        fs::write(&a, "a one\n").unwrap();
        fs::write(&b, "b one\n").unwrap();
        commit_files_impl(
            &path,
            &[
                a.to_string_lossy().to_string(),
                b.to_string_lossy().to_string(),
            ],
            "Initial",
            "Test User",
            "test@example.com",
            None,
        )
        .unwrap();

        (temp_dir, path)
    }

    fn head_tree_has(repo_path: &str, rel: &str) -> bool {
        let repo = Repository::open(repo_path).unwrap();
        let tree = repo
            .head()
            .unwrap()
            .peel_to_commit()
            .unwrap()
            .tree()
            .unwrap();
        tree.get_path(std::path::Path::new(rel)).is_ok()
    }

    fn head_hash(repo_path: &str) -> String {
        let repo = Repository::open(repo_path).unwrap();
        repo.head()
            .unwrap()
            .peel_to_commit()
            .unwrap()
            .id()
            .to_string()
    }

    fn index_blob_of(repo_path: &str, rel: &str) -> Option<String> {
        let repo = Repository::open(repo_path).unwrap();
        let index = repo.index().unwrap();
        index
            .get_path(std::path::Path::new(rel), 0)
            .map(|e| e.id.to_string())
    }

    #[test]
    fn test_commit_file_stages_a_deletion_for_a_tracked_path_gone_from_disk() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");

        fs::remove_file(&a).unwrap();
        commit_file_impl(
            &path,
            &a.to_string_lossy(),
            "Delete a",
            "Test User",
            "test@example.com",
            None,
        )
        .unwrap();

        assert!(!head_tree_has(&path, "a.txt"), "a.txt should be deleted");
        assert!(head_tree_has(&path, "b.txt"), "b.txt is untouched");
    }

    #[test]
    fn test_commit_file_rejects_a_path_neither_on_disk_nor_tracked() {
        let (temp_dir, path) = create_repo_with_two_files();
        let ghost = temp_dir.path().join("ghost.txt");

        let result = commit_file_impl(
            &path,
            &ghost.to_string_lossy(),
            "Commit a ghost",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(
            matches!(result, Err(GitError::FileNotFound { .. })),
            "expected FILE_NOT_FOUND, got {result:?}"
        );
    }

    #[test]
    fn test_commit_files_stages_a_deletion_alongside_an_edit_in_one_commit() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        let b = temp_dir.path().join("b.txt");

        // The motivating shape: one decision that removes one file and
        // changes another has to be one commit, or the history stops
        // recording decisions.
        fs::remove_file(&a).unwrap();
        fs::write(&b, "b two\n").unwrap();

        let before = head_hash(&path);
        commit_files_impl(
            &path,
            &[
                a.to_string_lossy().to_string(),
                b.to_string_lossy().to_string(),
            ],
            "Drop a, change b",
            "Test User",
            "test@example.com",
            None,
        )
        .unwrap();

        let repo = Repository::open(&path).unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        assert_eq!(head.parent_count(), 1);
        assert_eq!(
            head.parent(0).unwrap().id().to_string(),
            before,
            "exactly one commit, so the decision reverts as one operation"
        );
        assert!(!head_tree_has(&path, "a.txt"));
        assert!(head_tree_has(&path, "b.txt"));
    }

    #[test]
    fn test_commit_files_rejects_a_path_neither_on_disk_nor_tracked() {
        let (temp_dir, path) = create_repo_with_two_files();
        let ghost = temp_dir.path().join("ghost.txt");

        let result = commit_files_impl(
            &path,
            &[ghost.to_string_lossy().to_string()],
            "Commit a ghost",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(
            matches!(result, Err(GitError::FileNotFound { .. })),
            "expected FILE_NOT_FOUND, got {result:?}"
        );
    }

    #[test]
    fn test_commit_files_leaves_index_and_head_untouched_when_a_later_path_fails() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        let ghost = temp_dir.path().join("ghost.txt");

        fs::write(&a, "a two\n").unwrap();
        let head_before = head_hash(&path);
        let index_before = index_blob_of(&path, "a.txt").unwrap();

        // The failing path is last, so a loop that validated as it staged
        // would already have written a.txt's new content into the index.
        let result = commit_files_impl(
            &path,
            &[
                a.to_string_lossy().to_string(),
                ghost.to_string_lossy().to_string(),
            ],
            "Should not land",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(
            matches!(result, Err(GitError::FileNotFound { .. })),
            "expected FILE_NOT_FOUND, got {result:?}"
        );
        assert_eq!(head_hash(&path), head_before, "HEAD must not move");
        assert_eq!(
            index_blob_of(&path, "a.txt").unwrap(),
            index_before,
            "the index must not hold a partially staged set"
        );
    }

    #[test]
    fn test_commit_files_deduplicates_repeated_paths() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");

        fs::write(&a, "a two\n").unwrap();
        let listed = a.to_string_lossy().to_string();

        commit_files_impl(
            &path,
            &[listed.clone(), listed.clone(), listed],
            "Same path three times",
            "Test User",
            "test@example.com",
            None,
        )
        .unwrap();

        let repo = Repository::open(&path).unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        let blob = head
            .tree()
            .unwrap()
            .get_path(std::path::Path::new("a.txt"))
            .unwrap()
            .id();
        assert_eq!(
            String::from_utf8(repo.find_blob(blob).unwrap().content().to_vec()).unwrap(),
            "a two\n"
        );
    }

    #[test]
    fn test_commit_files_treats_an_absolute_and_relative_form_as_one_path() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");

        fs::write(&a, "a two\n").unwrap();

        // De-duplication happens after paths are normalised to
        // repository-relative form, so the two spellings of one path collapse.
        commit_files_impl(
            &path,
            &[a.to_string_lossy().to_string(), "a.txt".to_string()],
            "One path, two spellings",
            "Test User",
            "test@example.com",
            None,
        )
        .unwrap();

        assert!(head_tree_has(&path, "a.txt"));
    }

    // ===== committer identity =====
    //
    // A tool that commits a decision a person made has two identities to
    // record: the person authored it, the tool performed it. git has carried
    // both since the beginning; these tests are about not dropping the second
    // one.

    /// `((author name, author email), (committer name, committer email))`.
    fn signatures_of(repo_path: &str, hash: &str) -> ((String, String), (String, String)) {
        let repo = Repository::open(repo_path).unwrap();
        let commit = repo
            .find_commit(git2::Oid::from_str(hash).unwrap())
            .unwrap();
        let author = commit.author();
        let committer = commit.committer();
        (
            (
                author.name().unwrap().to_string(),
                author.email().unwrap().to_string(),
            ),
            (
                committer.name().unwrap().to_string(),
                committer.email().unwrap().to_string(),
            ),
        )
    }

    fn committer(name: &str, email: &str) -> CommitOptions {
        CommitOptions {
            committer_name: Some(name.to_string()),
            committer_email: Some(email.to_string()),
        }
    }

    #[test]
    fn test_commit_file_records_the_committer_separately_from_the_author() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        fs::write(&a, "a two\n").unwrap();

        let hash = commit_file_impl(
            &path,
            &a.to_string_lossy(),
            "A decision the human made",
            "A Human",
            "human@example.com",
            Some(&committer("gantry", "gantry@example.com")),
        )
        .unwrap();

        let (author, committer) = signatures_of(&path, &hash);
        assert_eq!(
            author,
            ("A Human".to_string(), "human@example.com".to_string())
        );
        assert_eq!(
            committer,
            ("gantry".to_string(), "gantry@example.com".to_string())
        );
    }

    #[test]
    fn test_commit_files_records_the_committer_separately_from_the_author() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        fs::write(&a, "a two\n").unwrap();

        let hash = commit_files_impl(
            &path,
            &[a.to_string_lossy().to_string()],
            "A decision the human made",
            "A Human",
            "human@example.com",
            Some(&committer("gantry", "gantry@example.com")),
        )
        .unwrap();

        let (author, committer) = signatures_of(&path, &hash);
        assert_eq!(
            author,
            ("A Human".to_string(), "human@example.com".to_string())
        );
        assert_eq!(
            committer,
            ("gantry".to_string(), "gantry@example.com".to_string())
        );
    }

    #[test]
    fn test_commit_staged_changes_records_the_committer_separately_from_the_author() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        fs::write(&a, "a two\n").unwrap();
        stage_file_impl(&path, &a.to_string_lossy()).unwrap();

        let hash = commit_staged_changes_impl(
            &path,
            "A decision the human made",
            "A Human",
            "human@example.com",
            Some(&committer("gantry", "gantry@example.com")),
        )
        .unwrap();

        let (author, committer) = signatures_of(&path, &hash);
        assert_eq!(
            author,
            ("A Human".to_string(), "human@example.com".to_string())
        );
        assert_eq!(
            committer,
            ("gantry".to_string(), "gantry@example.com".to_string())
        );
    }

    #[test]
    fn test_commit_amend_records_the_committer_separately_from_the_author() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        fs::write(&a, "a two\n").unwrap();
        stage_file_impl(&path, &a.to_string_lossy()).unwrap();

        let hash = commit_amend_impl(
            &path,
            "Amended by a tool",
            Some("A Human"),
            Some("human@example.com"),
            Some(&committer("gantry", "gantry@example.com")),
        )
        .unwrap();

        let (author, committer) = signatures_of(&path, &hash);
        assert_eq!(
            author,
            ("A Human".to_string(), "human@example.com".to_string())
        );
        assert_eq!(
            committer,
            ("gantry".to_string(), "gantry@example.com".to_string())
        );
    }

    #[test]
    fn test_commit_without_a_committer_signs_both_trailers_as_the_author() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        fs::write(&a, "a two\n").unwrap();

        let hash = commit_files_impl(
            &path,
            &[a.to_string_lossy().to_string()],
            "No committer given",
            "A Human",
            "human@example.com",
            None,
        )
        .unwrap();

        let (author, committer) = signatures_of(&path, &hash);
        assert_eq!(
            author, committer,
            "every caller that predates the option must be unaffected"
        );
    }

    #[test]
    fn test_a_committer_name_without_an_email_is_refused() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        fs::write(&a, "a two\n").unwrap();

        let err = commit_files_impl(
            &path,
            &[a.to_string_lossy().to_string()],
            "Half an identity",
            "A Human",
            "human@example.com",
            Some(&CommitOptions {
                committer_name: Some("gantry".to_string()),
                committer_email: None,
            }),
        )
        .unwrap_err();

        match err {
            GitError::InvalidArgument { argument, .. } => {
                assert_eq!(argument, "committer_email")
            }
            other => panic!("expected InvalidArgument, got {:?}", other),
        }
    }

    #[test]
    fn test_a_committer_email_without_a_name_is_refused() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        fs::write(&a, "a two\n").unwrap();

        let err = commit_files_impl(
            &path,
            &[a.to_string_lossy().to_string()],
            "Half an identity",
            "A Human",
            "human@example.com",
            Some(&CommitOptions {
                committer_name: None,
                committer_email: Some("gantry@example.com".to_string()),
            }),
        )
        .unwrap_err();

        match err {
            GitError::InvalidArgument { argument, .. } => {
                assert_eq!(argument, "committer_name")
            }
            other => panic!("expected InvalidArgument, got {:?}", other),
        }
    }

    #[test]
    fn test_half_a_committer_is_refused_before_anything_is_staged() {
        let (temp_dir, path) = create_repo_with_two_files();
        let a = temp_dir.path().join("a.txt");
        fs::write(&a, "a two\n").unwrap();

        let head_before = head_hash(&path);
        let index_before = index_blob_of(&path, "a.txt");

        commit_files_impl(
            &path,
            &[a.to_string_lossy().to_string()],
            "Half an identity",
            "A Human",
            "human@example.com",
            Some(&CommitOptions {
                committer_name: Some("gantry".to_string()),
                committer_email: None,
            }),
        )
        .unwrap_err();

        assert_eq!(head_hash(&path), head_before, "HEAD must not move");
        assert_eq!(
            index_blob_of(&path, "a.txt"),
            index_before,
            "an identity the operation refuses must not leave the index staged"
        );
    }

    #[test]
    fn test_move_file_records_the_committer_separately_from_the_author() {
        let (_temp_dir, path) = create_repo_with_two_files();

        let hash = move_file_impl(
            &path,
            "a.txt",
            "moved/a.txt",
            "Move a.txt",
            "A Human",
            "human@example.com",
            Some(&committer("gantry", "gantry@example.com")),
        )
        .unwrap();

        assert!(head_tree_has(&path, "moved/a.txt"));
        assert!(!head_tree_has(&path, "a.txt"));

        let (author, committer) = signatures_of(&path, &hash);
        assert_eq!(
            author,
            ("A Human".to_string(), "human@example.com".to_string())
        );
        assert_eq!(
            committer,
            ("gantry".to_string(), "gantry@example.com".to_string())
        );
    }

    #[test]
    fn test_move_directory_records_the_committer_separately_from_the_author() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().to_string_lossy().to_string();
        init_repository_impl(&path).unwrap();

        let nested = temp_dir.path().join("chapters");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("one.md"), "one\n").unwrap();
        commit_files_impl(
            &path,
            &[nested.join("one.md").to_string_lossy().to_string()],
            "Initial",
            "Test User",
            "test@example.com",
            None,
        )
        .unwrap();

        let hash = move_directory_impl(
            &path,
            "chapters",
            "book/chapters",
            "Move the chapters",
            "A Human",
            "human@example.com",
            Some(&committer("gantry", "gantry@example.com")),
        )
        .unwrap();

        assert!(head_tree_has(&path, "book/chapters/one.md"));
        assert!(!head_tree_has(&path, "chapters/one.md"));

        let (author, committer) = signatures_of(&path, &hash);
        assert_eq!(
            author,
            ("A Human".to_string(), "human@example.com".to_string())
        );
        assert_eq!(
            committer,
            ("gantry".to_string(), "gantry@example.com".to_string())
        );
    }

    #[test]
    fn test_move_file_without_a_committer_signs_both_trailers_as_the_author() {
        let (_temp_dir, path) = create_repo_with_two_files();

        let hash = move_file_impl(
            &path,
            "a.txt",
            "moved/a.txt",
            "Move a.txt",
            "A Human",
            "human@example.com",
            None,
        )
        .unwrap();

        let (author, committer) = signatures_of(&path, &hash);
        assert_eq!(
            author, committer,
            "every caller that predates the option must be unaffected"
        );
    }

    /// Undoing a staged rename: move the file back, unstage both paths.
    /// The old path is absent from the index but present in HEAD, so
    /// unstaging it must restore its entry; the new path is absent from HEAD,
    /// so unstaging it must drop its entry and leave the file on disk alone.
    #[test]
    fn test_unstage_both_paths_undoes_a_staged_rename() {
        let test_repo = TestRepo::new().unwrap();
        test_repo
            .add_and_commit("old.md", "the page\n", "add page")
            .unwrap();
        fs::rename(test_repo.path.join("old.md"), test_repo.path.join("new.md")).unwrap();
        stage_rename_impl(test_repo.path_str(), "old.md", "new.md").unwrap();

        // Unstaging the new path keeps the file on disk.
        unstage_file_impl(test_repo.path_str(), "new.md").unwrap();
        assert!(test_repo.path.join("new.md").exists());

        fs::rename(test_repo.path.join("new.md"), test_repo.path.join("old.md")).unwrap();
        unstage_file_impl(test_repo.path_str(), "old.md").unwrap();

        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(
            status.is_clean,
            "undo must leave a clean tree: {:?}",
            status
        );
    }

    /// A staged deletion is a staged change: unstaging it restores the index
    /// entry from HEAD, and the working tree is untouched.
    #[test]
    fn test_unstage_file_restores_a_staged_deletion() {
        let test_repo = TestRepo::new().unwrap();
        test_repo
            .add_and_commit("doomed.md", "content\n", "add")
            .unwrap();
        stage_deletion_impl(test_repo.path_str(), "doomed.md").unwrap();

        unstage_file_impl(test_repo.path_str(), "doomed.md").unwrap();

        let index = test_repo.repo.index().unwrap();
        assert!(
            index
                .get_path(std::path::Path::new("doomed.md"), 0)
                .is_some(),
            "the index entry must be back"
        );
        let status = get_status_impl(test_repo.path_str()).unwrap();
        assert!(status.staged_files.is_empty(), "{:?}", status.staged_files);
    }

    /// A rename staged earlier is committed later by naming both paths. The
    /// old path is by then gone from disk and from the index, but HEAD has
    /// it: it is a deletion already staged, not a missing file.
    #[test]
    fn test_commit_files_commits_a_rename_staged_earlier() {
        let test_repo = TestRepo::new().unwrap();
        test_repo
            .add_and_commit("old.md", "the page\n", "add page")
            .unwrap();
        fs::rename(test_repo.path.join("old.md"), test_repo.path.join("new.md")).unwrap();
        stage_rename_impl(test_repo.path_str(), "old.md", "new.md").unwrap();

        commit_files_impl(
            test_repo.path_str(),
            &["old.md".to_string(), "new.md".to_string()],
            "rename page",
            "Test User",
            "test@example.com",
            None,
        )
        .expect("a staged rename commits by naming both paths");

        assert!(get_status_impl(test_repo.path_str()).unwrap().is_clean);
        let head = test_repo.repo.head().unwrap().peel_to_tree().unwrap();
        assert!(head.get_path(std::path::Path::new("old.md")).is_err());
        assert!(head.get_path(std::path::Path::new("new.md")).is_ok());
    }

    /// A path that is on disk, in the index and in HEAD nowhere is still
    /// FILE_NOT_FOUND, staged deletion or not.
    #[test]
    fn test_commit_files_still_refuses_a_path_that_never_existed() {
        let test_repo = TestRepo::new().unwrap();
        test_repo
            .add_and_commit("page.md", "the page\n", "add page")
            .unwrap();

        let result = commit_files_impl(
            test_repo.path_str(),
            &["never.md".to_string()],
            "commit",
            "Test User",
            "test@example.com",
            None,
        );

        assert!(
            matches!(result, Err(GitError::FileNotFound { .. })),
            "expected FileNotFound, got {result:?}"
        );
    }

    // ---- commitOnlyFiles: HEAD plus exactly the named paths ----

    fn only(repo: &TestRepo, paths: &[&str]) -> Result<String, GitError> {
        let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
        commit_only_files_impl(
            repo.path_str(),
            &paths,
            "commit only",
            "Test User",
            "test@example.com",
            None,
        )
    }

    fn head_blob(repo: &TestRepo, path: &str) -> Option<String> {
        let tree = repo.repo.head().ok()?.peel_to_tree().ok()?;
        let entry = tree.get_path(std::path::Path::new(path)).ok()?;
        let blob = repo.repo.find_blob(entry.id()).ok()?;
        Some(String::from_utf8_lossy(blob.content()).into_owned())
    }

    fn staged_paths(repo: &TestRepo) -> Vec<String> {
        let mut v = get_staged_files_impl(repo.path_str()).unwrap();
        v.sort();
        v
    }

    /// Twenty distinct lines, so a rename of it is detected.
    fn long_page(tag: &str) -> String {
        (0..20)
            .map(|i| format!("{} line {} of a page long enough to compare\n", tag, i))
            .collect()
    }

    #[test]
    fn test_commit_only_files_leaves_other_staged_changes_staged() {
        let repo = TestRepo::new().unwrap();
        repo.add_and_commit("a.md", "a1\n", "base").unwrap();
        repo.add_and_commit("b.md", "b1\n", "base b").unwrap();
        repo.add_file("a.md", "a2\n").unwrap();
        repo.add_file("b.md", "b2\n").unwrap();
        repo.stage_file("b.md").unwrap();

        only(&repo, &["a.md"]).unwrap();

        assert_eq!(head_blob(&repo, "a.md").as_deref(), Some("a2\n"));
        assert_eq!(head_blob(&repo, "b.md").as_deref(), Some("b1\n"));
        assert_eq!(staged_paths(&repo), vec!["b.md"], "b.md must stay staged");
    }

    #[test]
    fn test_commit_only_files_commits_disk_state_over_staged_state() {
        let repo = TestRepo::new().unwrap();
        repo.add_and_commit("a.md", "v1\n", "base").unwrap();
        repo.add_file("a.md", "v2\n").unwrap();
        repo.stage_file("a.md").unwrap();
        repo.add_file("a.md", "v3\n").unwrap();

        only(&repo, &["a.md"]).unwrap();

        assert_eq!(head_blob(&repo, "a.md").as_deref(), Some("v3\n"));
        assert!(get_status_impl(repo.path_str()).unwrap().is_clean);
    }

    #[test]
    fn test_commit_only_files_commits_a_staged_rename_as_a_unit() {
        for named in ["new.md", "old.md"] {
            let repo = TestRepo::new().unwrap();
            repo.add_and_commit("old.md", &long_page("p"), "base")
                .unwrap();
            repo.add_and_commit("other.md", "o1\n", "other").unwrap();
            fs::rename(repo.path.join("old.md"), repo.path.join("new.md")).unwrap();
            stage_rename_impl(repo.path_str(), "old.md", "new.md").unwrap();
            repo.add_file("other.md", "o2\n").unwrap();
            repo.stage_file("other.md").unwrap();

            only(&repo, &[named]).unwrap();

            assert_eq!(head_blob(&repo, "old.md"), None, "naming {named}");
            assert_eq!(
                head_blob(&repo, "new.md"),
                Some(long_page("p")),
                "naming {named}"
            );
            let status = get_status_impl(repo.path_str()).unwrap();
            assert!(
                status.renamed_files.is_empty(),
                "naming {named}: {status:?}"
            );
            assert_eq!(staged_paths(&repo), vec!["other.md"], "naming {named}");
        }
    }

    #[test]
    fn test_commit_only_files_commits_an_unstaged_move_as_a_unit() {
        let repo = TestRepo::new().unwrap();
        repo.add_and_commit("old.md", &long_page("p"), "base")
            .unwrap();
        fs::rename(repo.path.join("old.md"), repo.path.join("new.md")).unwrap();

        only(&repo, &["new.md"]).unwrap();

        assert_eq!(head_blob(&repo, "old.md"), None);
        assert!(head_blob(&repo, "new.md").is_some());
        assert!(get_status_impl(repo.path_str()).unwrap().is_clean);
    }

    #[test]
    fn test_commit_only_files_leaves_another_staged_rename_staged() {
        let repo = TestRepo::new().unwrap();
        repo.add_and_commit("old.md", &long_page("p"), "base")
            .unwrap();
        repo.add_and_commit("edit.md", "e1\n", "edit").unwrap();
        fs::rename(repo.path.join("old.md"), repo.path.join("new.md")).unwrap();
        stage_rename_impl(repo.path_str(), "old.md", "new.md").unwrap();
        repo.add_file("edit.md", "e2\n").unwrap();

        only(&repo, &["edit.md"]).unwrap();

        assert!(
            head_blob(&repo, "old.md").is_some(),
            "rename must not be committed"
        );
        assert_eq!(head_blob(&repo, "new.md"), None);
        let status = get_status_impl(repo.path_str()).unwrap();
        assert_eq!(status.renamed_files.len(), 1, "{status:?}");
        assert!(status.renamed_files[0].staged);
    }

    #[test]
    fn test_commit_only_files_commits_deletions() {
        let repo = TestRepo::new().unwrap();
        repo.add_and_commit("staged.md", "s\n", "base").unwrap();
        repo.add_and_commit("unstaged.md", "u\n", "base2").unwrap();
        fs::remove_file(repo.path.join("staged.md")).unwrap();
        stage_deletion_impl(repo.path_str(), "staged.md").unwrap();
        fs::remove_file(repo.path.join("unstaged.md")).unwrap();

        only(&repo, &["staged.md", "unstaged.md"]).unwrap();

        assert_eq!(head_blob(&repo, "staged.md"), None);
        assert_eq!(head_blob(&repo, "unstaged.md"), None);
        assert!(get_status_impl(repo.path_str()).unwrap().is_clean);
    }

    #[test]
    fn test_commit_only_files_nothing_to_commit_changes_nothing() {
        let repo = TestRepo::new().unwrap();
        repo.add_and_commit("a.md", "a\n", "base").unwrap();
        repo.add_file("b.md", "b\n").unwrap();
        repo.stage_file("b.md").unwrap();
        let head_before = repo.repo.head().unwrap().target().unwrap();

        let result = only(&repo, &["a.md"]);

        assert!(
            matches!(result, Err(GitError::NothingToCommit)),
            "got {result:?}"
        );
        assert_eq!(repo.repo.head().unwrap().target().unwrap(), head_before);
        assert_eq!(staged_paths(&repo), vec!["b.md"]);
    }

    #[test]
    fn test_commit_only_files_is_all_or_nothing() {
        let repo = TestRepo::new().unwrap();
        repo.add_and_commit("a.md", "a1\n", "base").unwrap();
        repo.add_file("a.md", "a2\n").unwrap();
        let head_before = repo.repo.head().unwrap().target().unwrap();

        let result = only(&repo, &["a.md", "missing.md"]);

        assert!(
            matches!(result, Err(GitError::FileNotFound { .. })),
            "got {result:?}"
        );
        assert_eq!(repo.repo.head().unwrap().target().unwrap(), head_before);
        assert!(staged_paths(&repo).is_empty());
    }

    #[test]
    fn test_commit_only_files_in_an_empty_repository() {
        let repo = TestRepo::new().unwrap();
        repo.add_file("first.md", "1\n").unwrap();
        repo.add_file("second.md", "2\n").unwrap();
        repo.stage_file("second.md").unwrap();

        only(&repo, &["first.md"]).unwrap();

        assert_eq!(head_blob(&repo, "first.md").as_deref(), Some("1\n"));
        assert_eq!(head_blob(&repo, "second.md"), None);
        assert_eq!(staged_paths(&repo), vec!["second.md"]);
    }
}
