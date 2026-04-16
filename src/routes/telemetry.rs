use crate::ai::client::analyze_with_ai;

use axum::{
    Json,
    response::IntoResponse,
    extract::{State, Query}
};
use std::collections::HashMap;
use crate::models::{
    TelemetryPayload,
    TelemetryResponse,
    ErrorResponse,
    AppState,
    Telemetry
};

pub enum TelemetryResult {
    Success(Json<TelemetryResponse>),
    Error(Json<ErrorResponse>),
}

impl IntoResponse for TelemetryResult {
    fn into_response(self) -> axum::response::Response {
        match self {
            TelemetryResult::Success(json) => json.into_response(),
            TelemetryResult::Error(json) => json.into_response(),
        }
    }
}

pub async fn post_telemetry(
    State(state): State<AppState>,
    Json(payload): Json<TelemetryPayload>
) -> TelemetryResult {
    if payload.device_id.is_empty() {
        return TelemetryResult::Error(Json(ErrorResponse {
            error: "device_id cannot be empty".to_string(),
        }));
    }
    if payload.timestamp <= 0 {
        return TelemetryResult::Error(Json(ErrorResponse {
            error: "timestamp must be greater than 0".to_string(),
        }));
    }

    let pool = match state.pool {
        Some(ref p) => p,
        None => {
            return TelemetryResult::Error(Json(ErrorResponse {
                error: "Database not available".to_string(),
            }));
        }
    };

    / -----------------------------
    // Basic Risk Assessment (Modus A)
    // -----------------------------
    let basic_risk = if payload.payload.contains_key("temperature") {
        let temp = payload.payload["temperature"].as_f64().unwrap_or(0.0);
        if temp > 80.0 {
            "high"
        } else if temp > 50.0 {
            "medium"
        } else {
            "low"
        }
    } else {
        "unknown"
    };

    // -----------------------------
    // KI-Analyse (Modus B)
    // -----------------------------
    let ai_result = analyze_with_ai(&payload, basic_risk).await;

    // -----------------------------
    // Hybrid Risk Decision (Modus C)
    // -----------------------------
    let final_risk = match &ai_result {
        Ok(ai) => {
            if ai.risk == "high" || basic_risk == "high" {
                "high"
            } else if ai.risk == "medium" || basic_risk == "medium" {
                "medium"
            } else {
                "low"
            }
        }
        Err(_) => basic_risk,
    };

    // Logging der Analyse
    tracing::info!(
        "Telemetry received | basic_risk={} | final_risk={}",
        basic_risk,
        final_risk
    );

    //extend response
    TelemetryResult::Success(Json(TelemetryResponse {
        status: format!("received (risk: {})", final_risk),
    }));

    // -----------------------------
    // DB Insert (unverändert)
    // -----------------------------
    match sqlx::query(
        "INSERT INTO telemetry (device_id, timestamp, payload)
         VALUES ($1, $2, $3)"
    )
        .bind(&payload.device_id)
        .bind(&payload.timestamp)
        .bind(&payload.payload)
        .execute(pool)
        .await
    {
        Ok(_) => {
            tracing::info!("Received telemetry: {:?}", payload);
            TelemetryResult::Success(Json(TelemetryResponse {
                status: "received".to_string(),
            }))
        }
        Err(e) => {
            tracing::error!("Failed to save telemetry: {:?}", e);
            TelemetryResult::Error(Json(ErrorResponse {
                error: "Failed to save telemetry".to_string(),
            }))
        }
    }
}

pub async fn get_telemetry(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Vec<Telemetry>> {
    let pool = state.pool.as_ref().expect("Database pool not initialized");

    // Optionaler Filter: ?device_id=ello-42
    if let Some(device_id) = params.get("device_id") {
        let rows = sqlx::query_as::<_, Telemetry>(
            "SELECT id, device_id, timestamp, payload
             FROM telemetry
             WHERE device_id = $1
             ORDER BY id DESC"
        )
            .bind(device_id)
            .fetch_all(pool)
            .await
            .unwrap();

        return Json(rows);
    }

    // Ohne Filter → alle Telemetrie-Einträge
    let rows = sqlx::query_as::<_, Telemetry>(
        "SELECT id, device_id, timestamp, payload
         FROM telemetry
         ORDER BY id DESC"
    )
        .fetch_all(pool)
        .await
        .unwrap();

    Json(rows)
}
