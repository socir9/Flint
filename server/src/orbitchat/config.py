from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    app_name: str = "OrbitChat API"
    environment: str = "development"
    model_config = SettingsConfigDict(env_prefix="ORBITCHAT_", extra="ignore")
