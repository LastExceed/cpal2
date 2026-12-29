use tap::Pipe;

use crate::config::{FlowConfig, StreamConfig, TopologyConfig};
use crate::config::spec::{FlowSpec, TopologySpec};
use crate::{CallbackInfo, CpalError, CpalResult, StreamInstant};

pub trait Host: Sized {
    type Stream: Stream;
    
    fn new() -> CpalResult<Self>;
}

pub trait Simplex: Host {
    type Source: Flow<true>;
    type Sink  : Flow<false>;

    fn sources(&self) -> CpalResult<Vec<Self::Source>>;
    fn sinks(&self) -> CpalResult<Vec<Self::Sink>>;
    // todo: peer_by_id

    fn create_input_stream(
        &self,
        peer    : Option<Self::Source>,
        flow    : Option<FlowConfig>,
        config  : StreamConfig,
        data_cb : impl FnMut(&[&[u8]], &CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream>;
    
    fn create_output_stream(
        &self,
        peer    : Option<Self::Sink>,
        flow    : Option<FlowConfig>,
        config  : StreamConfig,
        data_cb : impl FnMut(&mut [&mut [u8]], &CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream>;
}

pub trait Loopback: Simplex {
    fn create_loopback_stream(
        &self,
        peer    : Self::Sink, // NOT optional
        flow    : Option<FlowConfig>,
        config  : StreamConfig,
        data_cb : impl FnMut(&[&[u8]], &CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream>;
}

pub trait Duplex: Host {
    type Peer: Topology;
    
    fn peers(&self) -> CpalResult<Vec<Self::Peer>>;

    fn create_duplex_stream(
        &self,
        peer    : Option<Self::Peer>,
        topology: TopologyConfig,
        config  : StreamConfig,
        data_cb : impl FnMut(&[&[u8]], &mut [&mut [u8]], &CallbackInfo) + Send + 'static,
        error_cb: impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream>;
}

impl<Host: Duplex> Simplex for Host {
    type Source = Host::Peer;
    type Sink   = Host::Peer;

    fn sources(&self) -> CpalResult<Vec<Self::Source>> {
        self.peers()
    }

    fn sinks(&self) -> CpalResult<Vec<Self::Sink>> {
        self.peers()
    }

    fn create_input_stream(
        &self,
        peer       : Option<Self::Source>,
        flow       : Option<FlowConfig>,
        config     : StreamConfig,
        mut data_cb: impl FnMut(&[&[u8]], &CallbackInfo) + Send + 'static,
        error_cb   : impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream> {
        self.create_duplex_stream(
            peer,
            TopologyConfig { input: flow, output: None },
            config,
            move |in_, _out, cbi| { data_cb(in_, cbi) },
            error_cb
        )
    }

    fn create_output_stream(
        &self,
        peer       : Option<Self::Sink>,
        flow       : Option<FlowConfig>,
        config     : StreamConfig,
        mut data_cb: impl FnMut(&mut [&mut [u8]], &CallbackInfo) + Send + 'static,
        error_cb   : impl FnMut(CpalError) + Send + 'static
    ) -> CpalResult<Self::Stream> {
        self.create_duplex_stream(
            peer,
            TopologyConfig { input: None, output: flow },
            config,
            move |_in, out, cbi| { data_cb(out, cbi) },
            error_cb
        )
    }
}

pub trait DefaultPeers: Simplex {
    fn default_source(&self) -> CpalResult<Self::Source>;
    fn default_sink  (&self) -> CpalResult<Self::Sink  >;
}

pub trait Suspend: Simplex {
    fn suspend(&self) -> CpalResult<()>;
    fn resume (&self) -> CpalResult<()>;
}

pub trait Flow<const INPUT: bool> {
    fn flow(&self) -> CpalResult<Option<FlowSpec>>;
}

pub trait Topology {
    fn topology(&self) -> CpalResult<TopologySpec>;
}

impl<Peer: Topology, const INPUT: bool> Flow<INPUT> for Peer {
    fn flow(&self) -> CpalResult<Option<FlowSpec>> {
        let topology = self.topology()?;
        
        if INPUT { topology.input  }
        else     { topology.output }
        .pipe(Ok)
    }
} 

pub trait Stream {
    fn now(&mut self) -> CpalResult<StreamInstant>;
}

pub trait Pause: Stream {
    fn start(&mut self) -> CpalResult<()>;
    fn pause(&mut self) -> CpalResult<()>;
}

pub trait Drain: Pause {
    fn drain(&mut self) -> CpalResult<()>;
}
