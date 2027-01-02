{
  lib,
  aws-lc,
  pkg-config,
  rustPlatform,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "comfyui-workflow-mcp";
  version = "0.5.2";

  src = ../../..;

  cargoHash = "sha256-bTZ+lu6JgPmJWdvZXzeENk/tbeglOuu1zjfNcyHyTGE=";

  nativeBuildInputs = [
    pkg-config
  ];

  buildInputs = [
    aws-lc
  ];

  cargoBuildFlags = [
    "-p"
    "comfyui-workflow-mcp"
  ];

  cargoTestFlags = finalAttrs.cargoBuildFlags;

  doCheck = true;

  meta = {
    description = "A ComfyUI workflow MCP friendly to both humans and agents";
    homepage = "https://github.com/stellatlas/comfyui-workflow-mcp";
    changelog = "https://github.com/stellatlas/comfyui-workflow-mcp/releases/tag/v${finalAttrs.version}";
    license = lib.licenses.mit;
    maintainers = with lib.maintainers; [ knightfemale ];
    mainProgram = "comfyui-workflow-mcp";
    platforms = [
      "aarch64-darwin"
      "aarch64-linux"
      "x86_64-linux"
    ];
  };
})
