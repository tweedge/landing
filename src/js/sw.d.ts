declare const __PRECACHE__: string[];

interface WorkerGlobalScope {
  skipWaiting(): Promise<void>;
  clients: Clients;
  addEventListener(type: string, listener: (event: any) => void): void;
}
