mod cavlc;
pub mod data;
pub mod macroblock;

use crate::nal::pps;
use crate::nal::pps::{PicParamSetId, PicParameterSet};
use crate::nal::sps;
use crate::nal::sps::SeqParameterSet;
use crate::nal::{NalHeader, NalHeaderExtension};
use crate::rbsp::BitRead;
use crate::rbsp::BitReaderError;
use crate::Context;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliceFamily {
    P,
    B,
    I,
    SP,
    SI,
}
#[derive(Debug, PartialEq)]
pub enum SliceExclusive {
    /// All slices in the picture have the same type
    Exclusive,
    /// Other slices in the picture may have a different type than the current slice
    NonExclusive,
}
#[derive(Debug, PartialEq)]
pub struct SliceType {
    pub family: SliceFamily,
    pub exclusive: SliceExclusive,
}
impl SliceType {
    fn from_id(id: u32) -> Result<SliceType, SliceHeaderError> {
        match id {
            0 => Ok(SliceType {
                family: SliceFamily::P,
                exclusive: SliceExclusive::NonExclusive,
            }),
            1 => Ok(SliceType {
                family: SliceFamily::B,
                exclusive: SliceExclusive::NonExclusive,
            }),
            2 => Ok(SliceType {
                family: SliceFamily::I,
                exclusive: SliceExclusive::NonExclusive,
            }),
            3 => Ok(SliceType {
                family: SliceFamily::SP,
                exclusive: SliceExclusive::NonExclusive,
            }),
            4 => Ok(SliceType {
                family: SliceFamily::SI,
                exclusive: SliceExclusive::NonExclusive,
            }),
            5 => Ok(SliceType {
                family: SliceFamily::P,
                exclusive: SliceExclusive::Exclusive,
            }),
            6 => Ok(SliceType {
                family: SliceFamily::B,
                exclusive: SliceExclusive::Exclusive,
            }),
            7 => Ok(SliceType {
                family: SliceFamily::I,
                exclusive: SliceExclusive::Exclusive,
            }),
            8 => Ok(SliceType {
                family: SliceFamily::SP,
                exclusive: SliceExclusive::Exclusive,
            }),
            9 => Ok(SliceType {
                family: SliceFamily::SI,
                exclusive: SliceExclusive::Exclusive,
            }),
            _ => Err(SliceHeaderError::InvalidSliceType(id)),
        }
    }
}

#[derive(Debug)]
pub enum SliceHeaderError {
    RbspError(BitReaderError),
    InvalidSliceType(u32),
    InvalidSeqParamSetId(pps::PicParamSetIdError),
    UndefinedPicParamSetId(pps::PicParamSetId),
    UndefinedSeqParamSetId(sps::SeqParamSetId),
    ColourPlaneError(ColourPlaneError),
    InvalidModificationOfPicNumIdc(u32),
    InvalidMemoryManagementControlOperation(u32),
    InvalidSliceQpDelta(i32),
    InvalidSliceQsDelta(i32),
    InvalidDisableDeblockingFilterIdc(u32),
    /// `slice_alpha_c0_offset_div2` was outside the expected range of `-6` to `+6`
    InvalidSliceAlphaC0OffsetDiv2(i32),
    /// `slice_beta_offset_div2` was outside the expected range of `-6` to `+6`
    InvalidSliceBetaOffsetDiv2(i32),
    /// `num_ref_idx_l0_default_active_minus1` or num_ref_idx_l1_default_active_minus1` is
    /// greater than allowed 32.
    InvalidNumRefIdx(&'static str, u32),
    /// The header contained syntax elements that the parser isn't able to handle yet
    UnsupportedSyntax(&'static str),
}
impl From<BitReaderError> for SliceHeaderError {
    fn from(e: BitReaderError) -> Self {
        SliceHeaderError::RbspError(e)
    }
}
impl From<pps::PicParamSetIdError> for SliceHeaderError {
    fn from(e: pps::PicParamSetIdError) -> Self {
        SliceHeaderError::InvalidSeqParamSetId(e)
    }
}
impl From<ColourPlaneError> for SliceHeaderError {
    fn from(e: ColourPlaneError) -> Self {
        SliceHeaderError::ColourPlaneError(e)
    }
}

#[derive(Debug)]
pub enum ColourPlane {
    /// Indicates the _chroma_ colour plane
    Y,
    /// Indicates the _blue-difference_ colour plane
    Cb,
    /// Indicates the _red-difference_ colour plane
    Cr,
}
#[derive(Debug)]
pub enum ColourPlaneError {
    InvalidId(u8),
}
impl ColourPlane {
    fn from_id(id: u8) -> Result<ColourPlane, ColourPlaneError> {
        match id {
            0 => Ok(ColourPlane::Y),
            1 => Ok(ColourPlane::Cb),
            2 => Ok(ColourPlane::Cr),
            _ => Err(ColourPlaneError::InvalidId(id)),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Field {
    Top,
    Bottom,
}

#[derive(Debug, PartialEq)]
pub enum FieldPic {
    Frame,
    Field(Field),
}

#[derive(Debug, PartialEq)]
pub enum PicOrderCountLsb {
    Frame(u32),
    FieldsAbsolute {
        pic_order_cnt_lsb: u32,
        delta_pic_order_cnt_bottom: i32,
    },
    FieldsDelta([i32; 2]),
}

#[derive(Debug)]
pub enum NumRefIdxActive {
    P {
        num_ref_idx_l0_active_minus1: u32,
    },
    B {
        num_ref_idx_l0_active_minus1: u32,
        num_ref_idx_l1_active_minus1: u32,
    },
}
impl NumRefIdxActive {
    fn num_ref_idx_l0_active_minus1(&self) -> u32 {
        match *self {
            NumRefIdxActive::P {
                num_ref_idx_l0_active_minus1,
            } => num_ref_idx_l0_active_minus1,
            NumRefIdxActive::B {
                num_ref_idx_l0_active_minus1,
                ..
            } => num_ref_idx_l0_active_minus1,
        }
    }
    fn num_ref_idx_l1_active_minus1(&self) -> Option<u32> {
        match *self {
            NumRefIdxActive::P { .. } => None,
            NumRefIdxActive::B {
                num_ref_idx_l1_active_minus1,
                ..
            } => Some(num_ref_idx_l1_active_minus1),
        }
    }
}

#[derive(Debug)]
pub enum ModificationOfPicNums {
    Subtract(u32),
    Add(u32),
    LongTermRef(u32),
    /// MVC: `modification_of_pic_nums_idc` value `4`, reads `abs_diff_view_idx_minus1`
    SubtractViewIdx(u32),
    /// MVC: `modification_of_pic_nums_idc` value `5`, reads `abs_diff_view_idx_minus1`
    AddViewIdx(u32),
}
#[derive(Debug)]
pub enum RefPicListModifications {
    I,
    P {
        ref_pic_list_modification_l0: Vec<ModificationOfPicNums>,
    },
    B {
        ref_pic_list_modification_l0: Vec<ModificationOfPicNums>,
        ref_pic_list_modification_l1: Vec<ModificationOfPicNums>,
    },
}
impl RefPicListModifications {
    fn read<R: BitRead>(
        slice_family: &SliceFamily,
        r: &mut R,
        mvc: bool,
    ) -> Result<RefPicListModifications, SliceHeaderError> {
        Ok(match slice_family {
            SliceFamily::I | SliceFamily::SI => RefPicListModifications::I,
            SliceFamily::B => RefPicListModifications::B {
                ref_pic_list_modification_l0: Self::read_list(r, mvc)?,
                ref_pic_list_modification_l1: Self::read_list(r, mvc)?,
            },
            SliceFamily::P | SliceFamily::SP => RefPicListModifications::P {
                ref_pic_list_modification_l0: Self::read_list(r, mvc)?,
            },
        })
    }

    fn read_list<R: BitRead>(
        r: &mut R,
        mvc: bool,
    ) -> Result<Vec<ModificationOfPicNums>, SliceHeaderError> {
        let mut result = vec![];
        // either ref_pic_list_modification_flag_l0 or ref_pic_list_modification_flag_l1 depending
        // on call-site,
        if !r.read_bit("ref_pic_list_modification_flag")? {
            return Ok(result);
        }
        loop {
            match r.read_ue("modification_of_pic_nums_idc")? {
                0 => result.push(ModificationOfPicNums::Subtract(
                    r.read_ue("abs_diff_pic_num_minus1")?,
                )),
                1 => result.push(ModificationOfPicNums::Add(
                    r.read_ue("abs_diff_pic_num_minus1")?,
                )),
                2 => result.push(ModificationOfPicNums::LongTermRef(
                    r.read_ue("long_term_pic_num")?,
                )),
                3 => break,
                4 if mvc => result.push(ModificationOfPicNums::SubtractViewIdx(
                    r.read_ue("abs_diff_view_idx_minus1")?,
                )),
                5 if mvc => result.push(ModificationOfPicNums::AddViewIdx(
                    r.read_ue("abs_diff_view_idx_minus1")?,
                )),
                v => return Err(SliceHeaderError::InvalidModificationOfPicNumIdc(v)),
            }
        }
        Ok(result)
    }
}

#[derive(Debug)]
pub struct PredWeight {
    pub weight: i32,
    pub offset: i32,
}
#[derive(Debug)]
pub struct PredWeightTable {
    pub luma_log2_weight_denom: u32,
    pub chroma_log2_weight_denom: Option<u32>,
    pub luma_weights: Vec<Option<PredWeight>>,
    pub chroma_weights: Vec<Vec<PredWeight>>,
    pub luma_weights_l1: Vec<Option<PredWeight>>,
    pub chroma_weights_l1: Vec<Vec<PredWeight>>,
}
impl PredWeightTable {
    fn read<R: BitRead>(
        r: &mut R,
        slice_type: &SliceType,
        pps: &pps::PicParameterSet,
        sps: &sps::SeqParameterSet,
        num_ref_active: &Option<NumRefIdxActive>,
    ) -> Result<PredWeightTable, SliceHeaderError> {
        let chroma_array_type = if sps.chroma_info.separate_colour_plane_flag {
            // Per spec section 6.2: when separate_colour_plane_flag is 1,
            // ChromaArrayType is set to 0 (i.e. Monochrome).
            sps::ChromaFormat::Monochrome
        } else {
            sps.chroma_info.chroma_format
        };
        let luma_log2_weight_denom = r.read_ue("luma_log2_weight_denom")?;
        let chroma_log2_weight_denom = if chroma_array_type != sps::ChromaFormat::Monochrome {
            Some(r.read_ue("chroma_log2_weight_denom")?)
        } else {
            None
        };
        let num_ref_idx_l0_active_minus1 = num_ref_active
            .as_ref()
            .map(|n| n.num_ref_idx_l0_active_minus1())
            .unwrap_or_else(|| pps.num_ref_idx_l0_default_active_minus1);
        let mut luma_weights = Vec::with_capacity((num_ref_idx_l0_active_minus1 + 1) as usize);
        let mut chroma_weights = Vec::with_capacity((num_ref_idx_l0_active_minus1 + 1) as usize);
        for _ in 0..=num_ref_idx_l0_active_minus1 {
            if r.read_bit("luma_weight_l0_flag")? {
                luma_weights.push(Some(PredWeight {
                    weight: r.read_se("luma_weight_l0")?,
                    offset: r.read_se("luma_offset_l0")?,
                }));
            } else {
                luma_weights.push(None);
            }
            if chroma_array_type != sps::ChromaFormat::Monochrome {
                let mut weights = Vec::with_capacity(2);
                if r.read_bit("chroma_weight_l0_flag")? {
                    for _j in 0..2 {
                        weights.push(PredWeight {
                            weight: r.read_se("chroma_weight_l0")?,
                            offset: r.read_se("chroma_offset_l0")?,
                        });
                    }
                }
                chroma_weights.push(weights);
            }
        }
        let mut luma_weights_l1 = vec![];
        let mut chroma_weights_l1 = vec![];
        if slice_type.family == SliceFamily::B {
            let num_ref_idx_l1_active_minus1 = num_ref_active
                .as_ref()
                .and_then(|n| n.num_ref_idx_l1_active_minus1())
                .unwrap_or_else(|| pps.num_ref_idx_l1_default_active_minus1);
            luma_weights_l1.reserve((num_ref_idx_l1_active_minus1 + 1) as usize);
            chroma_weights_l1.reserve((num_ref_idx_l1_active_minus1 + 1) as usize);
            for _ in 0..=num_ref_idx_l1_active_minus1 {
                if r.read_bit("luma_weight_l1_flag")? {
                    luma_weights_l1.push(Some(PredWeight {
                        weight: r.read_se("luma_weight_l1")?,
                        offset: r.read_se("luma_offset_l1")?,
                    }));
                } else {
                    luma_weights_l1.push(None);
                }
                if chroma_array_type != sps::ChromaFormat::Monochrome {
                    let mut weights = Vec::with_capacity(2);
                    if r.read_bit("chroma_weight_l1_flag")? {
                        for _j in 0..2 {
                            weights.push(PredWeight {
                                weight: r.read_se("chroma_weight_l1")?,
                                offset: r.read_se("chroma_offset_l1")?,
                            });
                        }
                    }
                    chroma_weights_l1.push(weights);
                }
            }
        }
        Ok(PredWeightTable {
            luma_log2_weight_denom,
            chroma_log2_weight_denom,
            luma_weights,
            chroma_weights,
            luma_weights_l1,
            chroma_weights_l1,
        })
    }
}

#[derive(Debug)]
pub enum MemoryManagementControlOperation {
    /// `memory_management_control_operation` value of `1`
    ShortTermUnusedForRef { difference_of_pic_nums_minus1: u32 },
    /// `memory_management_control_operation` value of `2`
    LongTermUnusedForRef { long_term_pic_num: u32 },
    /// `memory_management_control_operation` value of `3`
    ShortTermUsedForLongTerm {
        difference_of_pic_nums_minus1: u32,
        long_term_frame_idx: u32,
    },
    /// `memory_management_control_operation` value of `4`
    MaxUsedLongTermFrameRef { max_long_term_frame_idx_plus1: u32 },
    /// `memory_management_control_operation` value of `5`
    AllRefPicturesUnused,
    /// `memory_management_control_operation` value of `6`
    CurrentUsedForLongTerm { long_term_frame_idx: u32 },
}

/// Decoded reference picture marking
#[derive(Debug)]
pub enum DecRefPicMarking {
    Idr {
        no_output_of_prior_pics_flag: bool,
        long_term_reference_flag: bool,
    },
    /// `adaptive_ref_pic_marking_mode_flag` equal to `0`
    SlidingWindow,
    /// `adaptive_ref_pic_marking_mode_flag` equal to `1`
    Adaptive(Vec<MemoryManagementControlOperation>),
}
impl DecRefPicMarking {
    fn read<R: BitRead>(
        r: &mut R,
        idr_pic_flag: bool,
    ) -> Result<DecRefPicMarking, SliceHeaderError> {
        Ok(if idr_pic_flag {
            DecRefPicMarking::Idr {
                no_output_of_prior_pics_flag: r.read_bit("no_output_of_prior_pics_flag")?,
                long_term_reference_flag: r.read_bit("long_term_reference_flag")?,
            }
        } else if r.read_bit("adaptive_ref_pic_marking_mode_flag")? {
            let mut ctl = vec![];
            loop {
                let op = match r.read_ue("memory_management_control_operation")? {
                    0 => break,
                    1 => {
                        let difference_of_pic_nums_minus1 =
                            r.read_ue("difference_of_pic_nums_minus1")?;
                        MemoryManagementControlOperation::ShortTermUnusedForRef {
                            difference_of_pic_nums_minus1,
                        }
                    }
                    2 => {
                        let long_term_pic_num = r.read_ue("long_term_pic_num")?;
                        MemoryManagementControlOperation::LongTermUnusedForRef { long_term_pic_num }
                    }
                    3 => {
                        let difference_of_pic_nums_minus1 =
                            r.read_ue("difference_of_pic_nums_minus1")?;
                        let long_term_frame_idx = r.read_ue("long_term_frame_idx")?;
                        MemoryManagementControlOperation::ShortTermUsedForLongTerm {
                            difference_of_pic_nums_minus1,
                            long_term_frame_idx,
                        }
                    }
                    4 => {
                        let max_long_term_frame_idx_plus1 =
                            r.read_ue("max_long_term_frame_idx_plus1")?;
                        MemoryManagementControlOperation::MaxUsedLongTermFrameRef {
                            max_long_term_frame_idx_plus1,
                        }
                    }
                    5 => MemoryManagementControlOperation::AllRefPicturesUnused,
                    6 => {
                        let long_term_frame_idx = r.read_ue("long_term_frame_idx")?;
                        MemoryManagementControlOperation::CurrentUsedForLongTerm {
                            long_term_frame_idx,
                        }
                    }
                    other => {
                        return Err(SliceHeaderError::InvalidMemoryManagementControlOperation(
                            other,
                        ))
                    }
                };
                ctl.push(op);
            }
            DecRefPicMarking::Adaptive(ctl)
        } else {
            DecRefPicMarking::SlidingWindow
        })
    }
}

#[derive(Debug)]
pub struct SliceHeader {
    pub first_mb_in_slice: u32,
    pub slice_type: SliceType,
    pub colour_plane: Option<ColourPlane>,
    pub frame_num: u16,
    pub field_pic: FieldPic,
    pub idr_pic_id: Option<u32>,
    pub pic_order_cnt_lsb: Option<PicOrderCountLsb>,
    pub redundant_pic_cnt: Option<u32>,
    pub direct_spatial_mv_pred_flag: Option<bool>,
    pub num_ref_idx_active: Option<NumRefIdxActive>,
    pub ref_pic_list_modification: Option<RefPicListModifications>,
    pub pred_weight_table: Option<PredWeightTable>,
    pub dec_ref_pic_marking: Option<DecRefPicMarking>,
    pub cabac_init_idc: Option<u32>,
    pub slice_qp_delta: i32,
    pub sp_for_switch_flag: Option<bool>,
    pub slice_qs: Option<u32>,
    pub disable_deblocking_filter_idc: u8,
    pub slice_alpha_c0_offset_div2: Option<i32>,
    pub slice_beta_offset_div2: Option<i32>,
    pub slice_group_change_cycle: Option<u32>,
}
impl SliceHeader {
    pub fn from_bits<'a, R: BitRead>(
        ctx: &'a Context,
        r: &mut R,
        header: NalHeader,
        header_extension: Option<&NalHeaderExtension>,
    ) -> Result<(SliceHeader, &'a SeqParameterSet, &'a PicParameterSet), SliceHeaderError> {
        let first_mb_in_slice = r.read_ue("first_mb_in_slice")?;
        let slice_type = SliceType::from_id(r.read_ue("slice_type")?)?;
        let pic_parameter_set_id = PicParamSetId::from_u32(r.read_ue("pic_parameter_set_id")?)?;
        let pps =
            ctx.pps_by_id(pic_parameter_set_id)
                .ok_or(SliceHeaderError::UndefinedPicParamSetId(
                    pic_parameter_set_id,
                ))?;
        let sps = ctx.sps_by_id(pps.seq_parameter_set_id).ok_or(
            SliceHeaderError::UndefinedSeqParamSetId(pps.seq_parameter_set_id),
        )?;
        let colour_plane = if sps.chroma_info.separate_colour_plane_flag {
            Some(ColourPlane::from_id(r.read::<2, _>("colour_plane_id")?)?)
        } else {
            None
        };
        let frame_num = r.read_var(u32::from(sps.log2_max_frame_num()), "frame_num")?;
        let field_pic = if let sps::FrameMbsFlags::Fields { .. } = sps.frame_mbs_flags {
            if r.read_bit("field_pic_flag")? {
                if r.read_bit("bottom_field_flag")? {
                    FieldPic::Field(Field::Bottom)
                } else {
                    FieldPic::Field(Field::Top)
                }
            } else {
                FieldPic::Frame
            }
        } else {
            FieldPic::Frame
        };
        let idr_pic_flag = match header.nal_unit_type() {
            crate::nal::UnitType::SliceLayerWithoutPartitioningIdr => true,
            crate::nal::UnitType::SliceExtension
            | crate::nal::UnitType::SliceExtensionViewComponent => {
                matches!(
                    header_extension,
                    Some(NalHeaderExtension::Mvc(ext)) if !ext.non_idr_flag()
                )
            }
            _ => false,
        };
        let idr_pic_id = if idr_pic_flag {
            Some(r.read_ue("idr_pic_id")?)
        } else {
            None
        };
        let pic_order_cnt_lsb = match sps.pic_order_cnt {
            sps::PicOrderCntType::TypeZero {
                log2_max_pic_order_cnt_lsb_minus4,
            } => {
                let pic_order_cnt_lsb = r.read_var(
                    u32::from(log2_max_pic_order_cnt_lsb_minus4) + 4,
                    "pic_order_cnt_lsb",
                )?;
                Some(
                    if pps.bottom_field_pic_order_in_frame_present_flag
                        && field_pic == FieldPic::Frame
                    {
                        let delta_pic_order_cnt_bottom = r.read_se("delta_pic_order_cnt_bottom")?;
                        PicOrderCountLsb::FieldsAbsolute {
                            pic_order_cnt_lsb,
                            delta_pic_order_cnt_bottom,
                        }
                    } else {
                        PicOrderCountLsb::Frame(pic_order_cnt_lsb)
                    },
                )
            }
            sps::PicOrderCntType::TypeOne {
                delta_pic_order_always_zero_flag,
                ..
            } => {
                if delta_pic_order_always_zero_flag {
                    Some(PicOrderCountLsb::FieldsDelta([0, 0]))
                } else {
                    let delta0 = r.read_se("delta_pic_order_cnt[0]")?;
                    if pps.bottom_field_pic_order_in_frame_present_flag
                        && field_pic == FieldPic::Frame
                    {
                        let delta1 = r.read_se("delta_pic_order_cnt[1]")?;
                        Some(PicOrderCountLsb::FieldsDelta([delta0, delta1]))
                    } else {
                        Some(PicOrderCountLsb::FieldsDelta([delta0, 0]))
                    }
                }
            }
            sps::PicOrderCntType::TypeTwo => None,
        };
        let redundant_pic_cnt = if pps.redundant_pic_cnt_present_flag {
            Some(r.read_ue("redundant_pic_cnt")?)
        } else {
            None
        };
        let direct_spatial_mv_pred_flag = if slice_type.family == SliceFamily::B {
            Some(r.read_bit("direct_spatial_mv_pred_flag")?)
        } else {
            None
        };
        let num_ref_idx_active = if slice_type.family == SliceFamily::P
            || slice_type.family == SliceFamily::SP
            || slice_type.family == SliceFamily::B
        {
            if r.read_bit("num_ref_idx_active_override_flag")? {
                let num_ref_idx_l0_active_minus1 =
                    read_num_ref_idx(r, "num_ref_idx_l0_active_minus1")?;
                Some(if slice_type.family == SliceFamily::B {
                    let num_ref_idx_l1_active_minus1 =
                        read_num_ref_idx(r, "num_ref_idx_l1_active_minus1")?;
                    NumRefIdxActive::B {
                        num_ref_idx_l0_active_minus1,
                        num_ref_idx_l1_active_minus1,
                    }
                } else {
                    NumRefIdxActive::P {
                        num_ref_idx_l0_active_minus1,
                    }
                })
            } else {
                None
            }
        } else {
            None
        };
        let ref_pic_list_modification = match header.nal_unit_type() {
            crate::nal::UnitType::SliceExtension
            | crate::nal::UnitType::SliceExtensionViewComponent => match header_extension {
                Some(NalHeaderExtension::Mvc(_)) => {
                    RefPicListModifications::read(&slice_type.family, r, true)?
                }
                _ => {
                    return Err(SliceHeaderError::UnsupportedSyntax(
                        "SVC slice_header not supported",
                    ));
                }
            },
            _ => RefPicListModifications::read(&slice_type.family, r, false)?,
        };
        let pred_weight_table = if (pps.weighted_pred_flag
            && (slice_type.family == SliceFamily::P || slice_type.family == SliceFamily::SP))
            || (pps.weighted_bipred_idc == 1 && slice_type.family == SliceFamily::B)
        {
            Some(PredWeightTable::read(
                r,
                &slice_type,
                pps,
                sps,
                &num_ref_idx_active,
            )?)
        } else {
            None
        };
        let dec_ref_pic_marking = if header.nal_ref_idc() == 0 {
            None
        } else {
            Some(DecRefPicMarking::read(r, idr_pic_flag)?)
        };
        let cabac_init_idc = if pps.entropy_coding_mode_flag
            && slice_type.family != SliceFamily::I
            && slice_type.family != SliceFamily::SI
        {
            Some(r.read_ue("cabac_init_idc")?)
        } else {
            None
        };
        let slice_qp_delta = r.read_se("slice_qp_delta")?;
        let qp_bd_offset_y = 6 * i32::from(sps.chroma_info.bit_depth_luma_minus8);
        let slice_qp_y = 26 + pps.pic_init_qp_minus26 + slice_qp_delta;
        if slice_qp_y < -qp_bd_offset_y || slice_qp_y > 51 {
            return Err(SliceHeaderError::InvalidSliceQpDelta(slice_qp_delta));
        }
        let mut sp_for_switch_flag = None;
        let slice_qs =
            if slice_type.family == SliceFamily::SP || slice_type.family == SliceFamily::SI {
                if slice_type.family == SliceFamily::SP {
                    sp_for_switch_flag = Some(r.read_bit("sp_for_switch_flag")?);
                }
                let slice_qs_delta = r.read_se("slice_qs_delta")?;
                let qs_y = 26 + pps.pic_init_qs_minus26 + slice_qs_delta;
                if qs_y < 0 || 51 < qs_y {
                    return Err(SliceHeaderError::InvalidSliceQsDelta(slice_qs_delta));
                }
                Some(qs_y as u32)
            } else {
                None
            };
        let mut disable_deblocking_filter_idc = 0;
        let mut slice_alpha_c0_offset_div2 = None;
        let mut slice_beta_offset_div2 = None;
        if pps.deblocking_filter_control_present_flag {
            disable_deblocking_filter_idc = {
                let v = r.read_ue("disable_deblocking_filter_idc")?;
                if v > 6 {
                    return Err(SliceHeaderError::InvalidDisableDeblockingFilterIdc(v));
                }
                v as u8
            };
            if disable_deblocking_filter_idc != 1 {
                let alpha = r.read_se("slice_alpha_c0_offset_div2")?;
                if alpha < -6 || 6 < alpha {
                    return Err(SliceHeaderError::InvalidSliceAlphaC0OffsetDiv2(alpha));
                }
                slice_alpha_c0_offset_div2 = Some(alpha);
                let beta = r.read_se("slice_beta_offset_div2")?;
                if beta < -6 || 6 < beta {
                    return Err(SliceHeaderError::InvalidSliceBetaOffsetDiv2(beta));
                }
                slice_beta_offset_div2 = Some(beta);
            }
        }
        let slice_group_change_cycle = if let Some(pps::SliceGroup::Changing {
            slice_group_change_rate_minus1,
            ..
        }) = &pps.slice_groups
        {
            let pic_size = sps.pic_size_in_map_units();
            let change_rate = slice_group_change_rate_minus1 + 1;
            let bits = (f64::from(pic_size) / f64::from(change_rate) + 1.0)
                .log2()
                .ceil() as u32;
            Some(r.read_var(bits, "slice_group_change_cycle")?)
        } else {
            None
        };
        if !r.has_more_rbsp_data("slice_header")? {
            return Err(SliceHeaderError::RbspError(BitReaderError::ReaderError(
                "slice_header",
                std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "slice header overran rbsp trailing bits",
                ),
            )));
        }
        let header = SliceHeader {
            first_mb_in_slice,
            slice_type,
            colour_plane,
            frame_num,
            field_pic,
            idr_pic_id,
            pic_order_cnt_lsb,
            redundant_pic_cnt,
            direct_spatial_mv_pred_flag,
            num_ref_idx_active,
            ref_pic_list_modification: Some(ref_pic_list_modification),
            pred_weight_table,
            dec_ref_pic_marking,
            cabac_init_idc,
            slice_qp_delta,
            sp_for_switch_flag,
            slice_qs,
            disable_deblocking_filter_idc,
            slice_alpha_c0_offset_div2,
            slice_beta_offset_div2,
            slice_group_change_cycle,
        };
        Ok((header, sps, pps))
    }
}

fn read_num_ref_idx<R: BitRead>(r: &mut R, name: &'static str) -> Result<u32, SliceHeaderError> {
    let val = r.read_ue(name)?;
    if val > 31 {
        return Err(SliceHeaderError::InvalidNumRefIdx(name, val));
    }
    Ok(val)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::nal::{Nal, RefNal};
    use hex_literal::hex;

    #[test]
    fn bits_read_gives_slice_header_length() {
        let mut ctx = crate::Context::default();
        let sps = RefNal::new(
            &hex!("67 4d 40 0a d9 04 26 c0 44 00 00 03 00 04 00 00 03 00 c8 3c 48 99 20")[..],
            &[],
            true,
        );
        ctx.put_seq_param_set(SeqParameterSet::from_bits(sps.rbsp_bits()).unwrap());
        let pps = RefNal::new(&hex!("68 cb c3 cb 20")[..], &[], true);
        let pps = PicParameterSet::from_bits(&ctx, pps.rbsp_bits()).unwrap();
        ctx.put_pic_param_set(pps);

        // IDR I-slice: header ends after slice_beta_offset_div2
        let idr = RefNal::new(&hex!("65 88 84 0a 7f e1 f2 1f 8a 00 07 fc")[..], &[], true);
        let mut bits = idr.rbsp_bits();
        SliceHeader::from_bits(&ctx, &mut bits, idr.header().unwrap(), None).unwrap();
        assert_eq!(bits.bits_read(), 28);

        // P-slice with pred_weight_table
        let p = RefNal::new(&hex!("41 9a 3b 01 8e 35 2b af f4 6f a2 7a")[..], &[], true);
        let mut bits = p.rbsp_bits();
        SliceHeader::from_bits(&ctx, &mut bits, p.header().unwrap(), None).unwrap();
        assert_eq!(bits.bits_read(), 31);
    }

    #[test]
    fn invalid_num_ref_idx() {
        // Examples from fuzz testing.
        let mut ctx = crate::Context::default();
        let sps = RefNal::new(
            &hex!("27 d2 d2 d6 d2 27 50 aa 27 01 56 56 08 41 c5")[..],
            &[],
            true,
        );
        let sps = SeqParameterSet::from_bits(sps.rbsp_bits()).unwrap();
        ctx.put_seq_param_set(sps);
        let pps = RefNal::new(&hex!("28 c5 56 6a 08 41 00 fd")[..], &[], true);
        let pps = PicParameterSet::from_bits(&ctx, pps.rbsp_bits()).unwrap();
        ctx.put_pic_param_set(pps);
        let nal = RefNal::new(&hex!("41 26 25 03 00")[..], &[], true);
        let r = SliceHeader::from_bits(&ctx, &mut nal.rbsp_bits(), nal.header().unwrap(), None);
        assert!(
            matches!(r, Err(SliceHeaderError::InvalidNumRefIdx(_, _))),
            "r={:#?}",
            r
        );
    }
}
