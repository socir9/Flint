export function renderArguments(profile: string): string[];
export function assertRenderProfile(
  profile: string,
  diagnostics:
    | {
        gpuDisabled?: boolean;
        features?: { gpu_compositing?: string; webgl?: string };
        renderer?: string;
      }
    | undefined,
): void;
