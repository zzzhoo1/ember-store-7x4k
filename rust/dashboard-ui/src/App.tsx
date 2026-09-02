import React,{useEffect,useRef,useState} from 'react'
import{LineChart,Line,XAxis,YAxis,Tooltip,ResponsiveContainer,CartesianGrid}from 'recharts'
import{Activity,Database,Server,Shield,AlertTriangle}from 'lucide-react'
import{connectLiveWS,fetchBuckets,fetchMetrics,fetchOverview,BucketSummary,DashboardOverview,ThroughputMetrics}from'./api'

const fmt=(n:number,u='')=>n>=1e9?`${(n/1e9).toFixed(1)}G${u}`:n>=1e6?`${(n/1e6).toFixed(1)}M${u}`:n>=1e3?`${(n/1e3).toFixed(1)}K${u}`:`${n}${u}`

const Card=({children}:{children:React.ReactNode})=>(
  <div style={{background:'var(--surface)',border:'1px solid var(--border)',borderRadius:12,padding:'1.25rem'}}>{children}</div>
)

export default function App(){
  const[overview,setOverview]=useState<DashboardOverview|null>(null)
  const[metrics,setMetrics]=useState<ThroughputMetrics[]>([])
  const[buckets,setBuckets]=useState<BucketSummary[]>([])
  const wsRef=useRef<WebSocket|null>(null)

  useEffect(()=>{
    fetchOverview().then(setOverview)
    fetchMetrics(60).then(setMetrics)
    fetchBuckets().then(setBuckets)
    wsRef.current=connectLiveWS(frame=>setMetrics(p=>[...p.slice(-59),frame]))
    return()=>wsRef.current?.close()
  },[])

  const cl=overview?.cluster,st=overview?.storage,tp=overview?.throughput

  const stats=[
    {icon:<Database size={18}/>,label:'Objects',       value:fmt(st?.total_objects??0)},
    {icon:<Activity size={18}/>,label:'Storage used',  value:`${st?.used_pct?.toFixed(1)??0}%`},
    {icon:<Server   size={18}/>,label:'Reads/s',       value:fmt(tp?.reads_per_sec??0)},
    {icon:<Activity size={18}/>,label:'Writes/s',      value:fmt(tp?.writes_per_sec??0)},
    {icon:<Shield   size={18}/>,label:'p99 latency',   value:`${tp?.p99_ms?.toFixed(1)??0} ms`},
    {icon:<AlertTriangle size={18}/>,label:'Down peers',value:String(cl?.peers.filter(p=>!p.healthy).length??0)},
  ]

  return(
    <div style={{maxWidth:1280,margin:'0 auto',padding:'2rem 1rem'}}>
      {/* header */}
      <div style={{display:'flex',alignItems:'center',gap:'0.75rem',marginBottom:'2rem'}}>
        <Database size={28} color='var(--accent)'/>
        <h1 style={{fontSize:'1.5rem',fontWeight:700}}>VaultS3 Dashboard</h1>
        <span style={{marginLeft:'auto',fontSize:'0.75rem',padding:'0.25rem 0.75rem',borderRadius:999,
          background:cl?.healthy?'#064e3b':'#7f1d1d',color:cl?.healthy?'var(--accent)':'var(--danger)'}}>
          ● {cl?.role??'…'} / term {cl?.term??'–'}
        </span>
      </div>

      {/* stat cards */}
      <div style={{display:'grid',gridTemplateColumns:'repeat(auto-fit,minmax(190px,1fr))',gap:'1rem',marginBottom:'1.5rem'}}>
        {stats.map(({icon,label,value})=>(
          <Card key={label}>
            <div style={{display:'flex',alignItems:'center',gap:6,color:'#94a3b8',fontSize:'0.8rem',marginBottom:4}}>{icon}{label}</div>
            <div style={{fontSize:'1.6rem',fontWeight:700}}>{value}</div>
          </Card>
        ))}
      </div>

      {/* throughput chart */}
      <div style={{marginBottom:'1.5rem'}}>
        <Card>
          <h2 style={{marginBottom:'1rem',fontSize:'1rem'}}>Throughput — last 60 s</h2>
          <ResponsiveContainer width='100%' height={220}>
            <LineChart data={metrics} margin={{top:0,right:16,bottom:0,left:0}}>
              <CartesianGrid stroke='var(--border)' strokeDasharray='3 3'/>
              <XAxis dataKey='timestamp' hide/>
              <YAxis tick={{fontSize:11,fill:'#94a3b8'}}/>
              <Tooltip contentStyle={{background:'var(--surface)',border:'1px solid var(--border)',borderRadius:8}}
                formatter={(v:number,name:string)=>[v.toFixed(1),name]}/>
              <Line type='monotone' dataKey='reads_per_sec'  stroke='var(--accent)' dot={false} name='reads/s'/>
              <Line type='monotone' dataKey='writes_per_sec' stroke='#6366f1'       dot={false} name='writes/s'/>
            </LineChart>
          </ResponsiveContainer>
        </Card>
      </div>

      {/* buckets + peers */}
      <div style={{display:'grid',gridTemplateColumns:'1fr 1fr',gap:'1rem'}}>
        <Card>
          <h2 style={{marginBottom:'1rem',fontSize:'1rem'}}>Top Buckets</h2>
          <table style={{width:'100%',borderCollapse:'collapse',fontSize:'0.85rem'}}>
            <thead><tr style={{color:'#94a3b8'}}>
              {['Bucket','Objects','Size','Ver'].map(h=><th key={h} style={{textAlign:'left',paddingBottom:8,fontWeight:500}}>{h}</th>)}
            </tr></thead>
            <tbody>{buckets.map(b=>(
              <tr key={b.name} style={{borderTop:'1px solid var(--border)'}}>
                <td style={{padding:'6px 0'}}>{b.name}</td>
                <td>{fmt(b.object_count)}</td>
                <td>{fmt(b.size_bytes,'B')}</td>
                <td style={{color:b.versioning?'var(--accent)':'#94a3b8'}}>{b.versioning?'On':'Off'}</td>
              </tr>
            ))}</tbody>
          </table>
        </Card>

        <Card>
          <h2 style={{marginBottom:'1rem',fontSize:'1rem'}}>Cluster Peers</h2>
          <table style={{width:'100%',borderCollapse:'collapse',fontSize:'0.85rem'}}>
            <thead><tr style={{color:'#94a3b8'}}>
              {['Node','Address','Status','Latency'].map(h=><th key={h} style={{textAlign:'left',paddingBottom:8,fontWeight:500}}>{h}</th>)}
            </tr></thead>
            <tbody>{(cl?.peers??[]).map(p=>(
              <tr key={p.id} style={{borderTop:'1px solid var(--border)'}}>
                <td style={{padding:'6px 0'}}>{p.id}</td>
                <td style={{color:'#94a3b8'}}>{p.addr}</td>
                <td style={{color:p.healthy?'var(--accent)':'var(--danger)'}}>{p.healthy?'● OK':'● Down'}</td>
                <td>{p.latency_ms} ms</td>
              </tr>
            ))}</tbody>
          </table>
        </Card>
      </div>
    </div>
  )
}
