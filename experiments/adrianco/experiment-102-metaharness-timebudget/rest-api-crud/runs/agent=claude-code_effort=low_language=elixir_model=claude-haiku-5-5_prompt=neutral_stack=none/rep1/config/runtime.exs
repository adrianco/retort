import Config

if config_env() != :test do
  config :book_api, port: String.to_integer(System.get_env("PORT", "4000"))
end
