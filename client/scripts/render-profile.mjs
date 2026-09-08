export function renderArguments(profile) {
  if (!["auto", "software", "gpu"].includes(profile)) throw new Error("Unknown render profile");
  if (profile === "gpu" && process.env.ORBITCHAT_GPU_DEVICE === "/dev/dxg")
    return ["--use-gl=angle", "--use-angle=gl"];
  return profile === "software" ? ["--disable-gpu"] : [];
}
export function assertRenderProfile(profile, diagnostics) {
  if (profile === "auto") return;
  if (!diagnostics) throw new Error("Missing actual packaged rendering diagnostics");
  if (profile === "software") {
    if (!diagnostics.gpuDisabled || diagnostics.features?.gpu_compositing === "enabled")
      throw new Error("Software profile did not disable hardware compositing");
    return;
  }
  if (profile !== "gpu") throw new Error("Unknown render profile");
  if (
    diagnostics.gpuDisabled ||
    diagnostics.features?.gpu_compositing !== "enabled" ||
    diagnostics.features?.webgl !== "enabled" ||
    !diagnostics.renderer ||
    /swiftshader|llvmpipe|softpipe|software/i.test(diagnostics.renderer)
  )
    throw new Error("GPU profile fell back to software or lacks runtime proof");
}
