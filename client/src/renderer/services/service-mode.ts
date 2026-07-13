export type ServiceMode = "real" | "mock";

export interface ServiceModeEnvironment {
  MODE?: string;
  PROD?: boolean;
  VITE_SERVICE_MODE?: string;
}

export function resolveServiceMode(environment: ServiceModeEnvironment): ServiceMode {
  if (environment.MODE === "test") return "mock";
  const requested = environment.VITE_SERVICE_MODE;
  if (requested === undefined || requested === "" || requested === "real") return "real";
  if (requested === "mock") {
    if (environment.PROD) throw new Error("Mock services are forbidden in production builds.");
    return "mock";
  }
  throw new Error(`Unsupported OrbitChat service mode: ${requested}`);
}
