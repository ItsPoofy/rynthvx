use std::sync::Arc;
use crate::synthesis::{inference::Sequence,voice::{Result,VoiceError}};
use super::{render::VocoderOutput,stream::NeuralStream};

const PACKET_FRAMES:usize=35;
// The acoustic and vocoder networks both look a few frames ahead. Past the end
// of a phrase they see zeros, which stand for an average sound rather than
// silence, so a phrase that has faded out would end in an audible pop.
/// Final acoustic frames that can be disturbed by the missing look-ahead.
const EDGE_FRAMES:usize=10;
/// Frames held past the end for the vocoder to look at, then discarded.
const TAIL_FRAMES:usize=16;
/// Band level below which a frame is silent. The model's floor is about -11.3.
const SILENT_BAND:f32=-10.0;
pub(super) struct Sv2Packets {
    seeds:Arc<[u64]>,
    physical:Vec<f32>,
    controls:Vec<f32>,
    has_controls:Option<bool>,
    input_frames:usize,
    output_frames:usize,
    finished:bool,
}

impl Sv2Packets {
    pub(super) fn new(seeds:Arc<[u64]>)->Self {
        Self{seeds,physical:Vec::new(),controls:Vec::new(),has_controls:None,input_frames:0,output_frames:0,finished:false}
    }
    pub(super) fn process(&mut self,neural:&mut NeuralStream<'_>,physical:&Sequence,controls:Option<&Sequence>,end:bool)->Result<VocoderOutput> {
        physical.validate()?;
        if self.finished || physical.channels!=72 || controls.is_some_and(|c|c.channels!=2 || c.frames!=physical.frames) {
            return Err(VoiceError::new("Invalid AI2 vocoder packet input"));
        }
        if let Some(controls)=controls {controls.validate()?;}
        if physical.frames>0 {
            let present=controls.is_some();
            if self.has_controls.is_some_and(|previous|previous!=present) {return Err(VoiceError::new("AI2 metadata presence changed within a context"));}
            self.has_controls=Some(present);
        }
        self.input_frames=self.input_frames.checked_add(physical.frames).ok_or_else(||VoiceError::new("AI2 packet frame count overflow"))?;
        if self.input_frames>self.seeds.len() {return Err(VoiceError::new("AI2 physical input exceeds its record seed source"));}
        self.physical.extend_from_slice(&physical.values);
        if let Some(controls)=controls {self.controls.extend_from_slice(&controls.values);}
        // Keep the edge back until it is known whether the phrase ends there.
        let reserve=if end {0}else{EDGE_FRAMES+1};
        let tail=if end {self.hold_end()}else{0};
        let mut primary=Vec::new();let mut secondary=Vec::new();let mut metadata=Vec::new();let mut flushed=false;
        while self.physical.len()/72>=PACKET_FRAMES+reserve || end&&!self.physical.is_empty() {
            let frames=(self.physical.len()/72).min(PACKET_FRAMES);
            let final_packet=end&&self.physical.len()==frames*72;
            // The postfilter retains seeds while the neural pipeline delays audio.
            // Advance by submitted frames, even when the last packet emitted nothing.
            let seed_start = self.input_frames - self.physical.len() / 72;
            let seed_end=seed_start.checked_add(frames).ok_or_else(||VoiceError::new("AI2 seed cursor overflow"))?;
            let seeds=self.seeds.get(seed_start..seed_end).ok_or_else(||VoiceError::new("AI2 input cursor exceeds record seed source"))?;
            neural.append_frame_noise_seeds(seeds)?;
            let input=Sequence::new(frames,72,self.physical.drain(..frames*72).collect())?;
            let controls=if self.has_controls==Some(true) {Some(Sequence::new(frames,2,self.controls.drain(..frames*2).collect())?)}else{None};
            let output=neural.process(&input,controls.as_ref(),final_packet)?;
            self.output_frames+=output.primary.frames;
            primary.extend(output.primary.values);secondary.extend(output.secondary.values);metadata.extend(output.metadata);
            flushed=final_packet;
        }
        if end&&!flushed {
            let input=Sequence::zeros(0,72)?;
            let controls=if self.has_controls==Some(true) {Some(Sequence::zeros(0,2)?)}else{None};
            let output=neural.process(&input,controls.as_ref(),true)?;
            self.output_frames+=output.primary.frames;
            primary.extend(output.primary.values);secondary.extend(output.secondary.values);metadata.extend(output.metadata);
        }
        if end {
            if self.input_frames!=self.output_frames || !self.physical.is_empty() || !self.controls.is_empty() {
                return Err(VoiceError::new("AI2 vocoder packet tail does not align"));
            }
            self.finished=true;
            // Every held frame was emitted by this call.
            let kept=(primary.len()/240).checked_sub(tail)
                .ok_or_else(||VoiceError::new("AI2 vocoder tail exceeds its final output"))?;
            primary.truncate(kept*240);secondary.truncate(kept*240);metadata.truncate(kept);
        }
        Ok(VocoderOutput{primary:Sequence::from_values(240,primary)?,secondary:Sequence::from_values(240,secondary)?,metadata})
    }

    /// Continue the end of the phrase past its last frame. Returns the added frames.
    fn hold_end(&mut self)->usize {
        let frames=self.physical.len()/72;
        if frames==0 {return 0;}
        if frames>EDGE_FRAMES {
            let steady=frames-EDGE_FRAMES-1;
            let row=self.physical[steady*72..(steady+1)*72].to_vec();
            if row[3..67].iter().all(|&band|band<SILENT_BAND) {
                for frame in self.physical[(steady+1)*72..].chunks_exact_mut(72) {frame.copy_from_slice(&row);}
            }
        }
        let last=self.physical[(frames-1)*72..].to_vec();
        let last_controls=self.controls.last_chunk::<2>().copied();
        for _ in 0..TAIL_FRAMES {
            self.physical.extend_from_slice(&last);
            if let Some(controls)=last_controls {self.controls.extend(controls);}
        }
        // Discarded frames still consume noise. Any fixed seeds will do.
        self.seeds=self.seeds[..self.input_frames].iter().copied().chain(1..=TAIL_FRAMES as u64).collect();
        self.input_frames+=TAIL_FRAMES;
        TAIL_FRAMES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packets(rows:&[f32])->Sv2Packets {
        let mut packets=Sv2Packets::new((0..rows.len() as u64).collect());
        for &level in rows {packets.physical.extend([level;72]);packets.controls.extend([level;2]);}
        packets.input_frames=rows.len();
        packets
    }

    #[test]
    fn a_silent_ending_replaces_its_disturbed_edge() {
        let mut rows=vec![-1.0;5];rows.extend([-11.26;15]);rows.extend([-9.0,-7.0,-6.0]);
        let mut value=packets(&rows);
        assert_eq!(value.hold_end(),TAIL_FRAMES);
        assert_eq!(value.physical.len(),(rows.len()+TAIL_FRAMES)*72);
        assert_eq!(value.controls.len(),(rows.len()+TAIL_FRAMES)*2);
        assert!(value.physical[5*72..].iter().all(|&level|level==-11.26));
        assert_eq!(value.seeds.len(),value.input_frames);
        assert_eq!(value.seeds[..rows.len()],(0..rows.len() as u64).collect::<Vec<_>>());
    }

    #[test]
    fn an_audible_ending_is_only_extended() {
        let rows=[-1.0,-2.0,-3.0,-4.0,-5.0,-4.0,-3.0,-2.0,-1.0,-2.0,-3.0,-4.0];
        let mut value=packets(&rows);
        value.hold_end();
        for (frame,level) in value.physical.chunks_exact(72).zip(rows) {assert_eq!(frame[0],level);}
        assert!(value.physical[rows.len()*72..].iter().all(|&level|level==-4.0));
        assert_eq!(packets(&[]).hold_end(),0);
    }
}
