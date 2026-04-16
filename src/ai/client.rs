use serde::{Deserialize, Serialize};
use crate::models::TelemetryPayload;

#[derive(Debug, Serialize, Deserialize)]
pub struct AiAnalysis {
    pub risk: String,
    pub anomaly_score: f32,
    pub explanation: String,
}

pub async fn analyze_with_ai(
    payload: &TelemetryPayload,
    basic_risk: &str,
) -> Result<AiAnalysis, String> {
    let prompt = format!(
        "You are an expert telemetry risk analyst.

Basic risk assessment: {}

Telemetry:
device_id: {}
timestamp: {}
payload: {}

Analyze the data and return ONLY valid JSON with:
- risk: low, medium, high
- anomaly_score: 0.0 to 1.0
- explanation: short explanation",
        basic_risk,
        payload.device_id,
        payload.timestamp,
        serde_json::to_string(&payload.payload).unwrap()
    );

    let raw = call_ai_api(prompt).await?;

    let parsed: AiAnalysis = serde_json::from_str(&raw)
        .map_err(|e| format!("Failed to parse AI response: {}", e))?;

    Ok(parsed)
}

async fn call_ai_api(prompt: String) -> Result<String, String> {
    let endpoint = std::env::var("AZURE_OPENAI_ENDPOINT")
        .map_err(|_| "AZURE_OPENAI_ENDPOINT not set".to_string())?;

    let api_key = std::env::var("AZURE_OPENAI_API_KEY")
        .map_err(|_| "AZURE_OPENAI_API_KEY not set".to_string())?;

    let deployment = std::env::var("AZURE_OPENAI_DEPLOYMENT")
        .map_err(|_| "AZURE_OPENAI_DEPLOYMENT not set".to_string())?;

    let url = format!(
        "{}/openai/deployments/{}/chat/completions?api-version=2024-02-15-preview",
        endpoint.trim_end_matches('/'),
        deployment
    );

    let body = serde_json::json!({
        "messages": [
            { "role": "user", "content": prompt }
        ]
    });

    let client = reqwest::Client::new();

    let res = client
        .post(&url)
        .header("api-key", api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("AI request failed: {}", e))?;

    let json: serde_json::Value = res
        .json()
        .await
        .map_err(|e| format!("AI response invalid JSON: {}", e))?;

    let content = json["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("AI response missing content".to_string())?;

    Ok(content.to_string())
}
