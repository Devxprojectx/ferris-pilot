from __future__ import annotations

from dataclasses import dataclass
from typing import Callable

@dataclass
class Provider:
    name: str
    models: list[str]
    handler: Callable[[str, str], dict]
    healthy: bool = True

class ProviderRouter:
    def __init__(self) -> None:
        self.providers: list[Provider] = []
        self.register(Provider("local", ["local-safe"], lambda prompt, model: {"provider": "local", "model": model, "output": f"Local-only response: {prompt}"}))

    def register(self, provider: Provider) -> None:
        self.providers.append(provider)

    def models(self) -> list[dict]:
        return [{"provider": p.name, "model": model, "healthy": p.healthy} for p in self.providers for model in p.models]

    def route(self, prompt: str, model: str | None = None) -> dict:
        for provider in self.providers:
            if provider.healthy and (model is None or model in provider.models):
                selected = model or provider.models[0]
                try:
                    return provider.handler(prompt, selected)
                except Exception:
                    continue
        raise RuntimeError("no healthy provider available")
