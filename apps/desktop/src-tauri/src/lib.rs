mod mail;
mod platform;
mod shield;
mod vault;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_updater::Builder::new()
                .pubkey(platform::updates::UPDATE_PUBLIC_KEY)
                .build(),
        )
        .setup(|app| {
            platform::storage::initialize(app.handle())
                .expect("failed to initialize Elyra local storage");
            vault::store::initialize(app.handle()).expect("failed to initialize Elyra Vault");
            platform::reporting::initialize(app.handle())
                .expect("failed to initialize Elyra diagnostics");
            platform::updates::initialize(app.handle());
            mail::senders::initialize(app.handle())
                .expect("failed to initialize Elyra sender rules");
            mail::mailbox::initialize(app.handle())
                .expect("failed to initialize Elyra mailbox engine");
            shield::attachments::initialize(app.handle())
                .expect("failed to initialize Elyra attachment scanning");
            mail::priority::initialize(app.handle())
                .expect("failed to initialize Elyra priority engine");
            mail::providers::initialize(app.handle())
                .expect("failed to initialize Elyra provider accounts");
            mail::sync::initialize(app.handle()).expect("failed to initialize Elyra sync state");
            shield::policy::initialize(app.handle())
                .expect("failed to initialize Elyra security controls");
            shield::threats::initialize(app.handle())
                .expect("failed to initialize Elyra threat intelligence");
            platform::integrations::initialize(app.handle())
                .expect("failed to initialize Elyra integrations");
            shield::analyzer::initialize(app.handle()).expect("failed to initialize Elyra Shield");
            shield::reputation::initialize(app.handle())
                .expect("failed to initialize Elyra sender reputation");
            vault::keys::initialize(app.handle())
                .expect("failed to initialize Elyra key management");
            let _ = platform::reporting::record(
                app.handle(),
                "info",
                "app",
                "app.start",
                "Elyra desktop started",
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            platform::storage::initialize_local_storage,
            platform::storage::cache_email,
            platform::storage::list_cached_emails,
            platform::storage::set_local_setting,
            platform::storage::get_local_settings,
            platform::storage::set_local_settings,
            platform::storage::delete_local_setting,
            platform::reporting::log_diagnostic_event,
            platform::reporting::list_diagnostic_events,
            platform::reporting::export_diagnostic_report,
            platform::reporting::get_crash_reporting_status,
            platform::reporting::set_crash_reporting_enabled,
            platform::reporting::get_diagnostic_logging_status,
            platform::reporting::set_diagnostic_logging_enabled,
            platform::reporting::clear_diagnostic_log,
            mail::mailbox::mailbox_stats,
            mail::mailbox::seed_demo_mailbox,
            mail::mailbox::reset_demo_mailbox,
            mail::mailbox::refresh_mailbox,
            mail::mailbox::list_mailbox,
            mail::mailbox::get_message,
            mail::mailbox::update_message,
            mail::mailbox::delete_message,
            mail::mailbox::bulk_update_messages,
            mail::mailbox::mark_all_read,
            mail::mailbox::empty_trash,
            mail::mailbox::save_draft,
            mail::mailbox::delete_draft,
            mail::mailbox::search_suggestions,
            mail::mailbox::export_mailbox,
            mail::search::advanced_search,
            mail::sync::queue_outgoing_message,
            mail::sync::list_outgoing_queue,
            mail::sync::flush_outgoing_queue,
            mail::sync::retry_outgoing_message,
            mail::sync::discard_outgoing_message,
            mail::sync::get_sync_status,
            mail::sync::set_offline_mode,
            shield::attachments::scan_attachment,
            shield::attachments::scan_all_attachments,
            shield::attachments::scan_attachment_external,
            shield::attachments::get_attachment_content,
            mail::priority::refresh_priority_suggestions,
            mail::senders::list_sender_rules,
            mail::senders::save_sender_rule,
            mail::senders::delete_sender_rule,
            mail::senders::apply_sender_rules,
            shield::policy::get_security_status,
            vault::secrets::check_security_vault,
            vault::store::vault_action,
            vault::store::vault_status,
            shield::policy::list_audit_events,
            platform::integrations::list_integrations,
            platform::integrations::connect_integration,
            platform::integrations::test_integration,
            platform::integrations::set_integration_enabled,
            platform::integrations::remove_integration_key,
            shield::threats::scan_links,
            shield::analyzer::analyze_message,
            shield::analyzer::get_message_security,
            shield::analyzer::list_security_alerts,
            shield::analyzer::get_shield_summary,
            shield::analyzer::report_false_positive,
            shield::reputation::get_sender_reputation,
            shield::reputation::refresh_domain_reputation,
            shield::reputation::report_reputation_issue,
            vault::keys::list_crypto_keys,
            vault::keys::generate_crypto_key,
            vault::keys::rotate_crypto_key,
            vault::keys::revoke_crypto_key,
            vault::keys::export_public_key,
            vault::keys::import_public_key,
            vault::keys::list_crypto_contacts,
            vault::keys::verify_crypto_contact,
            vault::keys::revoke_crypto_contact,
            vault::keys::delete_crypto_contact,
            vault::keys::import_crypto_encryption_public_key,
            vault::keys::list_crypto_encryption_keys,
            vault::keys::generate_crypto_encryption_key,
            vault::keys::rotate_crypto_encryption_key,
            vault::keys::revoke_crypto_encryption_key,
            vault::keys::export_crypto_encryption_public_key,
            vault::crypto::generate_encryption_key,
            vault::crypto::encrypt_text,
            vault::crypto::decrypt_text,
            vault::crypto::encrypt_text_for_recipient,
            vault::crypto::seal_message_envelope,
            vault::crypto::open_message_envelope,
            vault::crypto::fingerprint,
            mail::send::send_email,
            mail::send::list_sent_emails,
            mail::providers::provider_presets,
            mail::providers::list_email_accounts,
            mail::providers::save_email_account,
            mail::providers::delete_email_account,
            mail::providers::test_email_account,
            mail::providers::test_email_settings,
            mail::oauth::oauth_providers,
            mail::oauth::oauth_start,
            mail::oauth::oauth_status,
            mail::oauth::oauth_revoke,
            mail::providers::sync_email_account,
            mail::providers::sync_all_accounts,
            platform::diagnostics::get_changelog,
            platform::diagnostics::get_app_diagnostics,
            platform::updates::get_update_preferences,
            platform::updates::set_update_preferences,
            platform::updates::check_for_updates,
            platform::updates::download_and_install_update,
            platform::cloud::cloud_register,
            platform::cloud::cloud_login,
            platform::cloud::cloud_session,
            platform::cloud::workspaces::cloud_workspace,
            platform::cloud::cloud_logout,
            platform::cloud::cloud_list_notifications,
            platform::cloud::cloud_send_notification,
            platform::cloud::cloud_mark_notification_read,
            platform::cloud::cloud_sync_cursor,
            platform::cloud::cloud_update_cursor,
            platform::cloud::cloud_health,
            platform::cloud::cloud_api_url,
            platform::cloud::cloud_set_api_url,
            platform::cloud::cloud_mail_status,
            platform::cloud::cloud_crash_report_preview,
            platform::cloud::cloud_upload_diagnostic_report,
            platform::cloud::cloud_list_reports,
            platform::cloud::cloud_delete_report,
            platform::cloud::cloud_events_start,
            platform::cloud::cloud_events_stop
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
