interface Window {
  LandingCore: any;
  LandingIcons: any;
  Landing: any;
  __LANDING_CONFIG_OVERRIDE__: any;
}

declare const __PRECACHE__: string[];
interface ServiceWorkerGlobalScope {
  skipWaiting(): Promise<void>;
}
interface Window {
  clients: Clients;
}
