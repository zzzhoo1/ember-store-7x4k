export interface ClusterStatus {
  node_id:string;role:string;term:number;commit_index:number;
  peers:PeerInfo[];healthy:boolean;uptime_secs:number;
}
export interface PeerInfo{id:string;addr:string;healthy:boolean;latency_ms:number}
export interface StorageStats{
  total_objects:number;total_bytes:number;bucket_count:number;
  shard_count:number;used_pct:number;
}
export interface ThroughputMetrics{
  timestamp:string;reads_per_sec:number;writes_per_sec:number;
  bytes_in:number;bytes_out:number;p50_ms:number;p95_ms:number;p99_ms:number;
}
export interface BucketSummary{
  name:string;object_count:number;size_bytes:number;created_at:string;versioning:boolean;
}
export interface DashboardOverview{
  cluster:ClusterStatus;storage:StorageStats;
  throughput:ThroughputMetrics;top_buckets:BucketSummary[];
}

const B='/dash'
export const fetchOverview = ():Promise<DashboardOverview> => fetch(`${B}/overview`).then(r=>r.json())
export const fetchMetrics  = (n=60):Promise<ThroughputMetrics[]> => fetch(`${B}/metrics?n=${n}`).then(r=>r.json())
export const fetchBuckets  = ():Promise<BucketSummary[]> => fetch(`${B}/buckets`).then(r=>r.json())
export const fetchAudit    = (limit=50) => fetch(`${B}/audit?limit=${limit}`).then(r=>r.json())

export function connectLiveWS(onFrame:(m:ThroughputMetrics)=>void){
  const proto=location.protocol==='https:'?'wss':'ws'
  const ws=new WebSocket(`${proto}://${location.host}/dash/ws`)
  ws.onmessage=e=>{try{onFrame(JSON.parse(e.data))}catch{}}
  return ws
}
