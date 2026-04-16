"""
foundry_client.py
Simple client for Azure OpenAI / Cognitive Services with two auth modes:
- key mode: uses AZURE_OPENAI_API_KEY header
- aad mode: uses azure-identity to acquire token for AZURE_OPENAI_AUDIENCE

Usage:
  from foundry_client import FoundryClient
  client = FoundryClient()
  resp = client.chat_completion(messages=[{"role":"user","content":"Hallo"}])
"""

import os
import json
import logging
from typing import List, Dict, Any, Optional

import requests

# Optional dependency for AAD token flow
try:
    from azure.identity import DefaultAzureCredential
    _HAS_AZURE_IDENTITY = True
except Exception:
    _HAS_AZURE_IDENTITY = False

log = logging.getLogger(__name__)
log.setLevel(os.getenv("LOG_LEVEL", "INFO"))


class AuthError(Exception):
    pass


class FoundryClient:
    def __init__(self):
        self.endpoint = os.getenv("AZURE_OPENAI_ENDPOINT")
        self.deployment = os.getenv("AZURE_OPENAI_DEPLOYMENT")
        self.auth_mode = os.getenv("AZURE_OPENAI_AUTH_MODE", "key").lower()
        self.api_key = os.getenv("AZURE_OPENAI_API_KEY")
        self.audience = os.getenv("AZURE_OPENAI_AUDIENCE")  # e.g. https://<resource>.openai.azure.com/.default

        if not self.endpoint or not self.deployment:
            raise ValueError("AZURE_OPENAI_ENDPOINT and AZURE_OPENAI_DEPLOYMENT must be set")

        if self.auth_mode == "key" and not self.api_key:
            raise ValueError("AZURE_OPENAI_API_KEY must be set when AZURE_OPENAI_AUTH_MODE=key")

        if self.auth_mode == "aad" and not _HAS_AZURE_IDENTITY:
            raise AuthError("azure-identity is required for AAD auth. Install azure-identity package")

        self._session = requests.Session()

    def _get_headers(self) -> Dict[str, str]:
        if self.auth_mode == "key":
            return {
                "Content-Type": "application/json",
                "api-key": self.api_key
            }
        # AAD mode
        token = self._get_aad_token()
        return {
            "Content-Type": "application/json",
            "Authorization": f"Bearer {token}"
        }

    def _get_aad_token(self) -> str:
        if not _HAS_AZURE_IDENTITY:
            raise AuthError("azure-identity not available")
        if not self.audience:
            raise ValueError("AZURE_OPENAI_AUDIENCE must be set for AAD auth")

        credential = DefaultAzureCredential()
        # audience should be like https://<resource>.openai.azure.com/.default
        token = credential.get_token(self.audience)
        return token.token

    def _url(self, path: str) -> str:
        base = self.endpoint.rstrip("/")
        return f"{base}{path}"

    def chat_completion(self, messages: List[Dict[str, str]], max_tokens: int = 256, temperature: float = 0.7) -> Dict[str, Any]:
        """
        Calls the chat completions endpoint for the configured deployment.
        """
        path = f"/openai/deployments/{self.deployment}/chat/completions?api-version=2023-05-15"
        url = self._url(path)
        payload = {
            "messages": messages,
            "max_tokens": max_tokens,
            "temperature": temperature
        }
        headers = self._get_headers()
        log.debug("POST %s payload=%s", url, payload)
        resp = self._session.post(url, headers=headers, json=payload, timeout=30)
        try:
            resp.raise_for_status()
        except Exception as e:
            log.error("Request failed: %s %s", resp.status_code, resp.text)
            raise
        return resp.json()

    # convenience wrapper
    def simple_chat(self, user_text: str) -> str:
        messages = [{"role": "user", "content": user_text}]
        result = self.chat_completion(messages=messages, max_tokens=150)
        # adapt parsing to the exact response shape of your deployment
        try:
            return result["choices"][0]["message"]["content"]
        except Exception:
            return json.dumps(result)


if __name__ == "__main__":
    # quick local smoke test (requires .env loaded)
    from dotenv import load_dotenv
    load_dotenv()
    client = FoundryClient()
    print(client.simple_chat("Hallo, teste Verbindung"))
