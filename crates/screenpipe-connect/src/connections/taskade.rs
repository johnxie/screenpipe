// screenpipe — AI that knows everything you've seen, said, or heard
// https://screenpipe.com

use super::{require_str, Category, FieldDef, Integration, IntegrationDef, ProxyAuth, ProxyConfig};
use anyhow::Result;
use async_trait::async_trait;
use screenpipe_secrets::SecretStore;
use serde_json::{Map, Value};

static DEF: IntegrationDef = IntegrationDef {
    id: "taskade",
    name: "Taskade",
    icon: "taskade",
    category: Category::Productivity,
    description: "Read and write Taskade projects and tasks through the proxy. Paths start with /api/v1: GET /api/v1/workspaces lists workspaces; GET /api/v1/workspaces/{workspace_id}/folders lists folders; GET /api/v1/me/projects lists projects; GET /api/v1/projects/{project_id}/tasks lists tasks; POST /api/v1/projects/{project_id}/tasks/ with {\"tasks\": [{\"contentType\": \"text/markdown\", \"content\": \"...\", \"placement\": \"beforeend\"}]} adds tasks; POST /api/v1/projects/{project_id}/tasks/{task_id}/complete completes a task; POST /api/v1/projects with {\"folderId\": \"<workspace or folder id>\", \"contentType\": \"text/markdown\", \"content\": \"# Title\"} creates a project. Authentication is injected automatically; do not supply tokens.",
    fields: &[FieldDef {
        key: "api_token",
        label: "Personal Access Token",
        secret: true,
        placeholder: "your Taskade personal access token",
        help_url: "https://www.taskade.com/settings/api",
    }],
};

pub struct Taskade;

#[async_trait]
impl Integration for Taskade {
    fn def(&self) -> &'static IntegrationDef {
        &DEF
    }

    fn proxy_config(&self) -> Option<&'static ProxyConfig> {
        static CFG: ProxyConfig = ProxyConfig {
            base_url: "https://www.taskade.com",
            auth: ProxyAuth::Bearer {
                credential_key: "api_token",
            },
            extra_headers: &[],
        };
        Some(&CFG)
    }

    async fn test(
        &self,
        client: &reqwest::Client,
        creds: &Map<String, Value>,
        _secret_store: Option<&SecretStore>,
    ) -> Result<String> {
        let token = require_str(creds, "api_token")?;
        let resp: Value = client
            .get("https://www.taskade.com/api/v1/workspaces")
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let count = resp["items"].as_array().map(|a| a.len()).unwrap_or(0);
        Ok(format!("authenticated: {} workspaces found", count))
    }
}

#[cfg(test)]
mod tests {
    use super::super::ProxyAuth;

    #[test]
    fn taskade_proxy_injects_bearer_token_on_taskade_origin() {
        let cfg = super::super::all_integrations()
            .into_iter()
            .find(|integration| integration.def().id == "taskade")
            .expect("taskade integration must be registered")
            .proxy_config()
            .expect("taskade must use the credential proxy");
        assert_eq!(cfg.base_url, "https://www.taskade.com");
        assert!(matches!(
            cfg.auth,
            ProxyAuth::Bearer {
                credential_key: "api_token"
            }
        ));
    }

    #[tokio::test]
    async fn taskade_context_exposes_proxy_without_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let manager = super::super::ConnectionManager::new(dir.path().to_path_buf(), None);
        manager
            .connect_instance(
                "taskade",
                Some("work"),
                serde_json::json!({"api_token": "tskdp_private-token"})
                    .as_object()
                    .unwrap()
                    .clone(),
            )
            .await
            .unwrap();

        assert!(manager.find_proxy_config("taskade").is_some());
        let context = super::super::render_context(dir.path(), 3030, None).await;
        assert!(context
            .contains("http://localhost:3030/connections/taskade/proxy/<api-path>?instance=work"));
        assert!(context.contains("/api/v1/workspaces"));
        assert!(context.contains("/api/v1/projects/{project_id}/tasks"));
        assert!(!context.contains("tskdp_private-token"));
    }
}
