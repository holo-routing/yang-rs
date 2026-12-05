//
// Copyright (c) The yang-rs Core Contributors
//
// SPDX-License-Identifier: MIT
//

//! YANG schema data.

use bitflags::bitflags;
use num_derive::FromPrimitive;
use num_traits::FromPrimitive;
use std::ffi::CString;
use std::mem;
use std::os::raw::{c_char, c_void};
use std::slice;

use crate::context::{Context, ContextFlags};
use crate::data::{Data, DataNodeRef};
use crate::error::{Error, Result};
use crate::iter::{
    Ancestors, Array, Getnext, IterSchemaFlags, NodeIterable, Set, Siblings,
    Traverse,
};
use crate::utils::*;
use libyang5_sys as ffi;

/// Available YANG schema tree structures representing YANG module.
#[derive(Clone, Debug)]
pub struct SchemaModule<'a> {
    pub(crate) context: &'a Context,
    pub(crate) raw: *mut ffi::lys_module,
}

/// Available YANG schema tree structures representing YANG submodule.
#[derive(Clone, Debug)]
pub struct SchemaSubmodule<'a> {
    pub(crate) module: SchemaModule<'a>,
    pub(crate) raw: *mut ffi::lysp_submodule,
}

/// Available YANG schema tree structures representing YANG import.
#[derive(Clone, Debug)]
pub struct SchemaImport<'a> {
    pub(crate) context: &'a Context,
    pub(crate) raw: *mut ffi::lysp_import,
}

/// Schema input formats accepted by libyang.
#[allow(clippy::upper_case_acronyms)]
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SchemaInputFormat {
    YANG = ffi::LYS_INFORMAT::LYS_IN_YANG,
    YIN = ffi::LYS_INFORMAT::LYS_IN_YIN,
}

/// Schema output formats accepted by libyang.
#[allow(clippy::upper_case_acronyms)]
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SchemaOutputFormat {
    YANG = ffi::LYS_OUTFORMAT::LYS_OUT_YANG,
    YIN = ffi::LYS_OUTFORMAT::LYS_OUT_YIN,
    TREE = ffi::LYS_OUTFORMAT::LYS_OUT_TREE,
}

/// Schema path format.
#[allow(clippy::upper_case_acronyms)]
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SchemaPathFormat {
    /// Descriptive path format used in log messages.
    LOG = ffi::LYSC_PATH_TYPE::LYSC_PATH_LOG,
    /// Similar to LOG except that schema-only nodes (choice, case) are
    /// skipped.
    DATA = ffi::LYSC_PATH_TYPE::LYSC_PATH_DATA,
}

bitflags! {
    /// Schema printer flags.
    pub struct SchemaPrinterFlags: u32 {
        /// Flag for output without indentation and formatting new lines.
        const SHRINK = ffi::LYS_PRINT_SHRINK;
        /// Print only top-level/reference node information, do not print
        /// information from the substatements.
        const NO_SUBSTMT = ffi::LYS_PRINT_NO_SUBSTMT;
    }
}

/// Generic YANG schema node.
#[derive(Clone, Debug)]
pub struct SchemaNode<'a> {
    pub(crate) context: &'a Context,
    pub(crate) raw: *mut ffi::lysc_node,
    kind: SchemaNodeKind,
}

/// YANG schema node kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SchemaNodeKind {
    Container,
    Case,
    Choice,
    Leaf,
    LeafList,
    List,
    AnyXml,
    AnyData,
    Rpc,
    Input,
    Output,
    Action,
    Notification,
}

/// YANG must substatement.
#[derive(Clone, Debug)]
pub struct SchemaStmtMust<'a> {
    context: &'a Context,
    raw: *mut ffi::lysc_must,
}

/// YANG when substatement.
#[derive(Clone, Debug)]
pub struct SchemaStmtWhen<'a> {
    context: &'a Context,
    raw: *mut ffi::lysc_when,
}

/// YANG leaf(-list) type.
#[derive(Clone, Debug)]
pub struct SchemaLeafType<'a> {
    context: &'a Context,
    raw: *mut ffi::lysc_type,
}

/// Range restriction of an integer or decimal64 type, or length restriction
/// of a string or binary type.
#[derive(Clone, Debug)]
pub struct SchemaRange<'a> {
    raw: *mut ffi::lysc_range,
    unsigned: bool,
    _marker: std::marker::PhantomData<&'a Context>,
}

/// Pattern restriction of a string type.
#[derive(Clone, Debug)]
pub struct SchemaPattern<'a> {
    raw: *mut ffi::lysc_pattern,
    _marker: std::marker::PhantomData<&'a Context>,
}

/// Member of an enumeration type.
#[derive(Clone, Debug)]
pub struct SchemaEnum<'a> {
    raw: *mut ffi::lysc_type_bitenum_item,
    _marker: std::marker::PhantomData<&'a Context>,
}

/// Member of a bits type.
#[derive(Clone, Debug)]
pub struct SchemaBit<'a> {
    raw: *mut ffi::lysc_type_bitenum_item,
    _marker: std::marker::PhantomData<&'a Context>,
}

/// YANG identity.
#[derive(Clone, Debug)]
pub struct SchemaIdentity<'a> {
    context: &'a Context,
    raw: *mut ffi::lysc_ident,
}

/// YANG extension instance.
#[derive(Clone, Debug)]
pub struct SchemaExtInstance {
    pub(crate) raw: *mut ffi::lysc_ext_instance,
}

/// YANG data value type.
#[derive(Copy, Clone, Debug, PartialEq, FromPrimitive)]
pub enum DataValueType {
    Unknown = 0,
    Binary = 1,
    Uint8 = 2,
    Uint16 = 3,
    Uint32 = 4,
    Uint64 = 5,
    String = 6,
    Bits = 7,
    Bool = 8,
    Dec64 = 9,
    Empty = 10,
    Enum = 11,
    IdentityRef = 12,
    InstanceId = 13,
    LeafRef = 14,
    Union = 15,
    Int8 = 16,
    Int16 = 17,
    Int32 = 18,
    Int64 = 19,
}

/// YANG data value.
#[derive(Clone, Debug, PartialEq)]
pub enum DataValue {
    Uint8(u8),
    Uint16(u16),
    Uint32(u32),
    Uint64(u64),
    Bool(bool),
    Empty,
    Int8(i8),
    Int16(i16),
    Int32(i32),
    Int64(i64),
    Other(String),
}

// ===== impl SchemaModule =====

impl<'a> SchemaModule<'a> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the module.
    pub fn as_raw(&self) -> *mut ffi::lys_module {
        self.raw
    }

    /// Name of the module.
    pub fn name(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).name })
    }

    /// Revision of the module.
    pub fn revision(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).revision })
    }

    /// Namespace of the module.
    pub fn namespace(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).ns })
    }

    /// Prefix of the module.
    pub fn prefix(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).prefix })
    }

    /// File path, if the schema was read from a file.
    pub fn filepath(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).filepath })
    }

    /// Party/company responsible for the module.
    pub fn organization(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).org })
    }

    /// Contact information for the module.
    pub fn contact(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).contact })
    }

    /// Description of the module.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// Cross-reference for the module.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }

    /// Make the specific module implemented.
    pub fn set_implemented(&self) -> Result<()> {
        let ret =
            unsafe { ffi::lys_set_implemented(self.raw, std::ptr::null_mut()) };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self.context));
        }

        Ok(())
    }

    /// Return true if the module is implemented, not just imported.
    pub fn is_implemented(&self) -> bool {
        unsafe { (*self.raw).implemented != 0 }
    }

    /// Get the current real status of the specified feature in the module.
    pub fn feature_value(&self, feature: &str) -> Result<bool> {
        let feature = CString::new(feature).unwrap();
        let ret = unsafe { ffi::lys_feature_value(self.raw, feature.as_ptr()) };
        match ret {
            ffi::LY_ERR::LY_SUCCESS => Ok(true),
            ffi::LY_ERR::LY_ENOT => Ok(false),
            _ => Err(Error::new(self.context)),
        }
    }

    /// Get YANG submodule of the given name and revision.
    ///
    /// If the revision is not specified, the schema with no revision is
    /// returned (if it is present in the context).
    pub fn get_submodule(
        &self,
        name: &str,
        revision: Option<&str>,
    ) -> Option<SchemaSubmodule<'a>> {
        let name = CString::new(name).unwrap();
        let revision_cstr;

        let revision_ptr = match revision {
            Some(revision) => {
                revision_cstr = CString::new(revision).unwrap();
                revision_cstr.as_ptr()
            }
            None => std::ptr::null(),
        };
        let module = unsafe {
            ffi::ly_ctx_get_submodule2(self.raw, name.as_ptr(), revision_ptr)
        };
        if module.is_null() {
            return None;
        }

        Some(SchemaSubmodule {
            module: self.clone(),
            raw: module as _,
        })
    }

    /// Get the latest revision of the YANG submodule specified by its name.
    ///
    /// YANG modules with no revision are supposed to be the oldest one.
    pub fn get_submodule_latest(
        &self,
        name: &str,
    ) -> Option<SchemaSubmodule<'a>> {
        let name = CString::new(name).unwrap();
        let module = unsafe {
            ffi::ly_ctx_get_submodule2_latest(self.raw, name.as_ptr())
        };
        if module.is_null() {
            return None;
        }

        Some(SchemaSubmodule {
            module: self.clone(),
            raw: module as _,
        })
    }

    /// Print schema tree in the specified format into a file descriptor.
    #[cfg(not(target_os = "windows"))]
    pub fn print_file<F: std::os::fd::AsRawFd>(
        &self,
        fd: F,
        format: SchemaOutputFormat,
        options: SchemaPrinterFlags,
    ) -> Result<()> {
        let ret = unsafe {
            ffi::lys_print_fd(
                fd.as_raw_fd(),
                self.raw,
                format as u32,
                options.bits(),
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self.context));
        }

        Ok(())
    }
    #[cfg(target_os = "windows")]
    pub fn print_file(
        &self,
        file: impl std::os::windows::io::AsRawHandle,
        format: SchemaOutputFormat,
        options: SchemaPrinterFlags,
    ) -> Result<()> {
        use libc::open_osfhandle;

        let raw_handle = file.as_raw_handle();

        let fd = unsafe { open_osfhandle(raw_handle as isize, 0) };

        let ret = unsafe {
            ffi::lys_print_fd(fd, self.raw, format as u32, options.bits())
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self.context));
        }

        Ok(())
    }

    /// Print schema tree in the specified format into a string.
    pub fn print_string(
        &self,
        format: SchemaOutputFormat,
        options: SchemaPrinterFlags,
    ) -> Result<String> {
        let mut cstr = std::ptr::null_mut();
        let cstr_ptr = &mut cstr;

        let ret = unsafe {
            ffi::lys_print_mem(
                cstr_ptr,
                self.raw,
                format as u32,
                options.bits(),
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self.context));
        }

        Ok(char_ptr_to_string(cstr, true))
    }

    /// Returns an iterator over the top-level data nodes.
    pub fn data(&self) -> Siblings<'a, SchemaNode<'a>> {
        let compiled = unsafe { (*self.raw).compiled };
        let rdata = if compiled.is_null() {
            std::ptr::null()
        } else {
            unsafe { (*compiled).data }
        };
        let data =
            unsafe { SchemaNode::from_raw_opt(self.context, rdata as *mut _) };
        Siblings::new(data)
    }

    /// Returns an iterator over the list of RPCs.
    pub fn rpcs(&self) -> Siblings<'a, SchemaNode<'a>> {
        let compiled = unsafe { (*self.raw).compiled };
        let rdata = if compiled.is_null() {
            std::ptr::null()
        } else {
            unsafe { (*compiled).rpcs }
        };
        let rpcs =
            unsafe { SchemaNode::from_raw_opt(self.context, rdata as *mut _) };
        Siblings::new(rpcs)
    }

    /// Returns an iterator over the list of notifications.
    pub fn notifications(&self) -> Siblings<'a, SchemaNode<'a>> {
        let compiled = unsafe { (*self.raw).compiled };
        let rdata = if compiled.is_null() {
            std::ptr::null()
        } else {
            unsafe { (*compiled).notifs }
        };
        let notifications =
            unsafe { SchemaNode::from_raw_opt(self.context, rdata as *mut _) };
        Siblings::new(notifications)
    }

    /// Returns an iterator over the list of extension instances.
    pub fn extensions(
        &self,
    ) -> impl Iterator<Item = SchemaExtInstance> + use<'a> {
        let compiled = unsafe { (*self.raw).compiled };
        if compiled.is_null() {
            return Array::new(self.context, std::ptr::null_mut(), 0);
        }
        let array = unsafe { (*compiled).exts };
        let ptr_size = mem::size_of::<ffi::lysc_ext_instance>();
        Array::new(self.context, array as *mut _, ptr_size)
    }

    /// Returns an iterator over the top-level data nodes. The iteration
    /// behavior is customizable using the provided `flags` option.
    pub fn top_level_nodes(
        &self,
        flags: IterSchemaFlags,
    ) -> impl Iterator<Item = SchemaNode<'a>> {
        Getnext::new(flags, None, Some(self.clone()))
    }

    /// Returns an iterator over all data nodes in the schema module
    /// (depth-first search algorithm).
    ///
    /// NOTE: augmentations (from other modules or from the module itself) are
    /// also iterated over.
    pub fn traverse(&self) -> impl Iterator<Item = SchemaNode<'a>> {
        let data = self.data().flat_map(|snode| snode.traverse());
        let rpcs = self.rpcs().flat_map(|snode| snode.traverse());
        let notifications =
            self.notifications().flat_map(|snode| snode.traverse());
        data.chain(rpcs).chain(notifications)
    }

    /// Returns an iterator over the list of imports.
    pub fn imports(&self) -> impl Iterator<Item = SchemaImport<'a>> {
        let parsed = unsafe { (*self.raw).parsed };
        if parsed.is_null() {
            return Array::new(self.context, std::ptr::null_mut(), 0);
        }
        let array = unsafe { (*parsed).imports };
        let ptr_size = mem::size_of::<ffi::lysp_import>();
        Array::new(self.context, array as *mut _, ptr_size)
    }

    /// Parse a schema module from a string
    pub fn parse_string(
        context: &'a Context,
        data: &str,
        schema_input_format: SchemaInputFormat,
    ) -> Result<Self> {
        let mut raw: *mut ffi::lys_module = std::ptr::null_mut();
        let data = CString::new(data).unwrap();
        let ret = unsafe {
            ffi::lys_parse_mem(
                context.raw,
                data.as_ptr(),
                schema_input_format as u32,
                &mut raw,
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(context));
        }
        Ok(Self { context, raw })
    }

    /// Parse a schema module from a file
    #[cfg(not(target_os = "windows"))]
    pub fn parse_file<F: std::os::fd::AsRawFd>(
        context: &'a Context,
        fd: F,
        schema_input_format: SchemaInputFormat,
    ) -> Result<Self> {
        let mut raw: *mut ffi::lys_module = std::ptr::null_mut();
        let ret = unsafe {
            ffi::lys_parse_fd(
                context.raw,
                fd.as_raw_fd(),
                schema_input_format as u32,
                &mut raw,
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(context));
        }
        Ok(Self { context, raw })
    }

    /// Parse a schema module from a file
    #[cfg(target_os = "windows")]
    pub fn parse_file<F: std::os::fd::AsRawFd>(
        context: &'a Context,
        file: impl std::os::windows::io::AsRawHandle,
        schema_input_format: SchemaInputFormat,
    ) -> Result<Self> {
        use libc::open_osfhandle;
        let raw_handle = file.as_raw_handle();
        let fd = unsafe { open_osfhandle(raw_handle as isize, 0) };

        let mut raw: *mut ffi::lys_module = std::ptr::null_mut();
        let ret = unsafe {
            ffi::lys_parse_fd(
                context.raw,
                fd.as_raw_fd(),
                schema_input_format as u32,
                &mut raw,
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(context));
        }
        Ok(Self { context, raw })
    }
}

unsafe impl<'a> Binding<'a> for SchemaModule<'a> {
    type CType = ffi::lys_module;
    type Container = Context;

    unsafe fn from_raw(
        context: &'a Context,
        raw: *mut ffi::lys_module,
    ) -> SchemaModule<'a> {
        SchemaModule { context, raw }
    }
}

impl PartialEq for SchemaModule<'_> {
    fn eq(&self, other: &SchemaModule<'_>) -> bool {
        self.raw == other.raw
    }
}

unsafe impl Send for SchemaModule<'_> {}
unsafe impl Sync for SchemaModule<'_> {}

// ===== impl SchemaSubmodule =====

impl SchemaSubmodule<'_> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the sub-module.
    pub fn as_raw(&self) -> *mut ffi::lysp_submodule {
        self.raw
    }

    /// Print schema tree in the specified format into a string.
    pub fn print_string(
        &self,
        format: SchemaOutputFormat,
        options: SchemaPrinterFlags,
    ) -> Result<String> {
        let mut cstr = std::ptr::null_mut();
        let cstr_ptr = &mut cstr;
        let mut ly_out = std::ptr::null_mut();
        let ret = unsafe { ffi::ly_out_new_memory(cstr_ptr, 0, &mut ly_out) };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self.module.context));
        }

        let ret = unsafe {
            ffi::lys_print_submodule(
                ly_out,
                self.raw,
                format as u32,
                0,
                options.bits(),
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self.module.context));
        }

        let string = char_ptr_to_string(cstr, false);
        unsafe { ffi::ly_out_free(ly_out, None, 0) };
        Ok(string)
    }
}

unsafe impl<'a> Binding<'a> for SchemaSubmodule<'a> {
    type CType = ffi::lysp_submodule;
    type Container = SchemaModule<'a>;

    unsafe fn from_raw(
        module: &'a SchemaModule<'a>,
        raw: *mut ffi::lysp_submodule,
    ) -> SchemaSubmodule<'a> {
        SchemaSubmodule {
            module: module.clone(),
            raw,
        }
    }
}

impl PartialEq for SchemaSubmodule<'_> {
    fn eq(&self, other: &SchemaSubmodule<'_>) -> bool {
        self.raw == other.raw
    }
}

unsafe impl Send for SchemaSubmodule<'_> {}
unsafe impl Sync for SchemaSubmodule<'_> {}

// ===== impl SchemaImport =====

impl<'a> SchemaImport<'a> {
    /// Import Module.
    pub fn module(&self) -> SchemaModule<'a> {
        let module = unsafe { (*self.raw).module };
        unsafe { SchemaModule::from_raw(self.context, module) }
    }

    /// Import module name.
    pub fn name(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).name })
    }

    /// Prefix used to reference definitions from the import module.
    pub fn prefix(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).prefix })
    }

    /// Description of the import.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// Cross-reference for the import.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }
}

unsafe impl<'a> Binding<'a> for SchemaImport<'a> {
    type CType = ffi::lysp_import;
    type Container = Context;

    unsafe fn from_raw(
        context: &'a Context,
        raw: *mut ffi::lysp_import,
    ) -> SchemaImport<'a> {
        SchemaImport { context, raw }
    }
}

unsafe impl Send for SchemaImport<'_> {}
unsafe impl Sync for SchemaImport<'_> {}

// ===== impl SchemaNode =====

impl<'a> SchemaNode<'a> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the node.
    pub fn as_raw(&self) -> *mut ffi::lysc_node {
        self.raw
    }

    #[doc(hidden)]
    fn check_flag(&self, flag: u32) -> bool {
        let flags = unsafe { (*self.raw).flags } as u32;
        flags & flag != 0
    }

    /// Schema node module.
    pub fn module(&self) -> SchemaModule<'a> {
        let module = unsafe { (*self.raw).module };
        unsafe { SchemaModule::from_raw(self.context, module) }
    }

    /// Returns the kind of the schema node.
    pub fn kind(&self) -> SchemaNodeKind {
        self.kind
    }

    /// Schema node name.
    pub fn name(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).name })
    }

    /// Description statement.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// Reference statement.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }

    /// Generate path of the node.
    pub fn path(&self, format: SchemaPathFormat) -> String {
        let buf = std::mem::MaybeUninit::<[c_char; 4096]>::uninit();
        let mut buf = unsafe { buf.assume_init() };

        let ret = unsafe {
            ffi::lysc_path(self.raw, format as u32, buf.as_mut_ptr(), buf.len())
        };
        if ret.is_null() {
            panic!("Failed to generate path of the schema node");
        }

        char_ptr_to_string(buf.as_ptr(), false)
    }

    /// Evaluate an xpath expression on the node.
    pub fn find_xpath(&self, xpath: &str) -> Result<Set<'a, SchemaNode<'a>>> {
        let xpath = CString::new(xpath).unwrap();
        let mut set = std::ptr::null_mut();
        let set_ptr = &mut set;
        let options = 0u32;

        let ret = unsafe {
            ffi::lys_find_xpath(
                std::ptr::null(),
                self.raw,
                xpath.as_ptr(),
                options,
                set_ptr,
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self.context));
        }

        let rnodes_count = unsafe { (*set).count } as usize;
        let slice = if rnodes_count == 0 {
            &[]
        } else {
            let rnodes = unsafe { (*set).__bindgen_anon_1.snodes };
            unsafe { slice::from_raw_parts(rnodes, rnodes_count) }
        };

        Ok(Set::new(self.context, slice))
    }

    /// Get a schema node based on the given data path (JSON format).
    pub fn find_path(&self, path: &str) -> Result<SchemaNode<'a>> {
        let path = CString::new(path).unwrap();

        let rnode = unsafe {
            ffi::lys_find_path(std::ptr::null(), self.raw, path.as_ptr(), 0)
        };
        if rnode.is_null() {
            return Err(Error::new(self.context));
        }

        Ok(unsafe { SchemaNode::from_raw(self.context, rnode as *mut _) })
    }

    /// Returns whether the node is a configuration node.
    pub fn is_config(&self) -> bool {
        match self.kind {
            SchemaNodeKind::Container
            | SchemaNodeKind::Case
            | SchemaNodeKind::Choice
            | SchemaNodeKind::Leaf
            | SchemaNodeKind::LeafList
            | SchemaNodeKind::List
            | SchemaNodeKind::AnyData => self.check_flag(ffi::LYS_CONFIG_W),
            _ => false,
        }
    }

    /// Returns whether the node is a state node.
    pub fn is_state(&self) -> bool {
        match self.kind {
            SchemaNodeKind::Container
            | SchemaNodeKind::Case
            | SchemaNodeKind::Choice
            | SchemaNodeKind::Leaf
            | SchemaNodeKind::LeafList
            | SchemaNodeKind::List
            | SchemaNodeKind::AnyData => self.check_flag(ffi::LYS_CONFIG_R),
            _ => false,
        }
    }

    /// Returns whether the node's status is "current".
    pub fn is_status_current(&self) -> bool {
        self.check_flag(ffi::LYS_STATUS_CURR)
    }

    /// Returns whether the node's status is "deprecated".
    pub fn is_status_deprecated(&self) -> bool {
        self.check_flag(ffi::LYS_STATUS_DEPRC)
    }

    /// Returns whether the node's status is "obsolete".
    pub fn is_status_obsolete(&self) -> bool {
        self.check_flag(ffi::LYS_STATUS_OBSLT)
    }

    /// Returns whether the node is mandatory.
    pub fn is_mandatory(&self) -> bool {
        match self.kind {
            SchemaNodeKind::Container
            | SchemaNodeKind::Choice
            | SchemaNodeKind::Leaf
            | SchemaNodeKind::LeafList
            | SchemaNodeKind::List
            | SchemaNodeKind::AnyData => self.check_flag(ffi::LYS_MAND_TRUE),
            _ => false,
        }
    }

    /// Returns whether the node is a non-presence container.
    pub fn is_np_container(&self) -> bool {
        match self.kind {
            SchemaNodeKind::Container => !self.check_flag(ffi::LYS_PRESENCE),
            _ => false,
        }
    }

    /// Returns whether the node is a list's key.
    pub fn is_list_key(&self) -> bool {
        match self.kind {
            SchemaNodeKind::Leaf => self.check_flag(ffi::LYS_KEY),
            _ => false,
        }
    }

    /// Returns whether the node is a keyless list.
    pub fn is_keyless_list(&self) -> bool {
        match self.kind {
            SchemaNodeKind::List => self.check_flag(ffi::LYS_KEYLESS),
            _ => false,
        }
    }

    /// Returns whether the node is an user-ordered list or leaf-list.
    pub fn is_user_ordered(&self) -> bool {
        match self.kind {
            SchemaNodeKind::LeafList | SchemaNodeKind::List => {
                self.check_flag(ffi::LYS_ORDBY_USER)
            }
            _ => false,
        }
    }

    /// Returns whether the node appears only in the schema tree and not in the
    /// data tree.
    pub fn is_schema_only(&self) -> bool {
        matches!(self.kind(), SchemaNodeKind::Choice | SchemaNodeKind::Case)
    }

    /// Returns whether the node is in the subtree of an input statement.
    pub fn is_within_input(&self) -> bool {
        match self.kind {
            SchemaNodeKind::Container
            | SchemaNodeKind::Case
            | SchemaNodeKind::Choice
            | SchemaNodeKind::Leaf
            | SchemaNodeKind::LeafList
            | SchemaNodeKind::List
            | SchemaNodeKind::AnyData => self.check_flag(ffi::LYS_IS_INPUT),
            _ => false,
        }
    }

    /// Returns whether the node is in the subtree of an output statement.
    pub fn is_within_output(&self) -> bool {
        match self.kind {
            SchemaNodeKind::Container
            | SchemaNodeKind::Case
            | SchemaNodeKind::Choice
            | SchemaNodeKind::Leaf
            | SchemaNodeKind::LeafList
            | SchemaNodeKind::List
            | SchemaNodeKind::AnyData => self.check_flag(ffi::LYS_IS_OUTPUT),
            _ => false,
        }
    }

    /// Returns whether the node is in the subtree of a notification statement.
    pub fn is_within_notification(&self) -> bool {
        match self.kind {
            SchemaNodeKind::Container
            | SchemaNodeKind::Case
            | SchemaNodeKind::Choice
            | SchemaNodeKind::Leaf
            | SchemaNodeKind::LeafList
            | SchemaNodeKind::List
            | SchemaNodeKind::AnyData => self.check_flag(ffi::LYS_IS_NOTIF),
            _ => false,
        }
    }

    /// Returns whether a default value is set.
    pub fn has_default(&self) -> bool {
        match self.kind {
            SchemaNodeKind::Case
            | SchemaNodeKind::Leaf
            | SchemaNodeKind::LeafList => self.check_flag(ffi::LYS_SET_DFLT),
            _ => false,
        }
    }

    /// The default value of the leaf (canonical string representation).
    pub fn default_value_canonical(&self) -> Result<Option<String>> {
        if self.kind() != SchemaNodeKind::Leaf {
            return Ok(None);
        }
        let dflt = unsafe { (*(self.raw as *const ffi::lysc_node_leaf)).dflt };
        if dflt.str_.is_null() {
            return Ok(None);
        }

        let mut canonical = std::ptr::null();
        let ret = unsafe {
            ffi::lyd_value_validate_dflt(
                self.raw,
                dflt.str_,
                dflt.prefixes,
                std::ptr::null(),
                std::ptr::null_mut(),
                &mut canonical,
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self.context));
        }
        let canonical_string = char_ptr_to_opt_string(canonical, false);
        unsafe {
            ffi::lydict_remove(self.context.raw, canonical);
        };
        Ok(canonical_string)
    }

    /// The default case of the choice.
    pub fn default_case(&self) -> Option<SchemaNode<'a>> {
        let default = unsafe {
            match self.kind() {
                SchemaNodeKind::Choice => {
                    (*(self.raw as *mut ffi::lysc_node_choice)).dflt
                }
                _ => return None,
            }
        };

        unsafe { SchemaNode::from_raw_opt(self.context, default as *mut _) }
    }

    // TODO: list of leaf-list default values.

    /// Type of the leaf(-list) node.
    pub fn leaf_type(&self) -> Option<SchemaLeafType<'a>> {
        let raw = unsafe {
            match self.kind() {
                SchemaNodeKind::Leaf => {
                    (*(self.raw as *mut ffi::lysc_node_leaf)).type_
                }
                SchemaNodeKind::LeafList => {
                    (*(self.raw as *mut ffi::lysc_node_leaflist)).type_
                }
                _ => return None,
            }
        };
        let ltype = unsafe { SchemaLeafType::from_raw(self.context, raw) };
        Some(ltype)
    }

    /// Validates a value of the leaf(-list), checking it against its type. An
    /// error is returned for any other kind of node.
    ///
    /// Values whose validity depends on other data (leafref and
    /// instance-identifier values) are only checked against their real
    /// type.
    pub fn validate_value(&self, value: &str) -> Result<()> {
        // libyang assumes the node is a leaf(-list), without checking it.
        if !matches!(
            self.kind(),
            SchemaNodeKind::Leaf | SchemaNodeKind::LeafList
        ) {
            return Err(Error {
                errcode: ffi::LY_ERR::LY_EINVAL,
                msg: Some("Schema node isn't a leaf(-list).".to_owned()),
                ..Default::default()
            });
        }
        let Ok(value_cstr) = CString::new(value) else {
            return Err(Error {
                errcode: ffi::LY_ERR::LY_EINVAL,
                msg: Some("Invalid character in value.".to_owned()),
                ..Default::default()
            });
        };
        let ret = unsafe {
            ffi::lyd_value_validate(
                self.raw,
                value_cstr.as_ptr(),
                value.len() as u32,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        match ret {
            ffi::LY_ERR::LY_SUCCESS | ffi::LY_ERR::LY_EINCOMPLETE => Ok(()),
            _ => Err(Error::new(self.context)),
        }
    }

    /// Returns the target nodes of a leafref leaf(-list), including those of
    /// the leafref members of a union type.
    pub fn leafref_targets(&self) -> Vec<SchemaNode<'a>> {
        let mut set = std::ptr::null_mut();
        let ret = unsafe { ffi::lysc_node_lref_targets(self.raw, &mut set) };
        if ret != ffi::LY_ERR::LY_SUCCESS || set.is_null() {
            return vec![];
        }
        let targets = unsafe {
            let count = (*set).count as usize;
            let snodes = (*set).__bindgen_anon_1.snodes;
            (0..count)
                .map(|index| {
                    SchemaNode::from_raw(self.context, *snodes.add(index))
                })
                .collect()
        };
        unsafe { ffi::ly_set_free(set, None) };
        targets
    }

    /// Units of the leaf(-list)'s type.
    pub fn units(&self) -> Option<&str> {
        let units = unsafe {
            match self.kind() {
                SchemaNodeKind::Leaf => {
                    (*(self.raw as *mut ffi::lysc_node_leaf)).units
                }
                SchemaNodeKind::LeafList => {
                    (*(self.raw as *mut ffi::lysc_node_leaflist)).units
                }
                _ => return None,
            }
        };

        char_ptr_to_opt_str(units)
    }

    /// The min-elements constraint.
    pub fn min_elements(&self) -> Option<u32> {
        let min = unsafe {
            match self.kind() {
                SchemaNodeKind::LeafList => {
                    (*(self.raw as *mut ffi::lysc_node_leaflist)).min
                }
                SchemaNodeKind::List => {
                    (*(self.raw as *mut ffi::lysc_node_list)).min
                }
                _ => return None,
            }
        };

        if min != 0 {
            Some(min)
        } else {
            None
        }
    }

    /// The max-elements constraint.
    pub fn max_elements(&self) -> Option<u32> {
        let max = unsafe {
            match self.kind() {
                SchemaNodeKind::LeafList => {
                    (*(self.raw as *mut ffi::lysc_node_leaflist)).max
                }
                SchemaNodeKind::List => {
                    (*(self.raw as *mut ffi::lysc_node_list)).max
                }
                _ => return None,
            }
        };
        if max != u32::MAX {
            Some(max)
        } else {
            None
        }
    }

    /// Array of must restrictions.
    pub fn musts(&self) -> Option<Array<'a, SchemaStmtMust<'a>>> {
        let array = unsafe { ffi::lysc_node_musts(self.raw) };
        let ptr_size = mem::size_of::<ffi::lysc_must>();
        Some(Array::new(self.context, array as *mut _, ptr_size))
    }

    /// Array of when statements.
    pub fn whens(&self) -> Array<'a, SchemaStmtWhen<'a>> {
        let array = unsafe { ffi::lysc_node_when(self.raw) };
        let ptr_size = mem::size_of::<*mut ffi::lysc_when>();
        Array::new(self.context, array as *mut _, ptr_size)
    }

    /// Array of actions.
    pub fn actions(&self) -> impl Iterator<Item = SchemaNode<'a>> + 'a {
        let rnode = unsafe {
            match self.kind {
                SchemaNodeKind::Container => {
                    (*(self.raw as *mut ffi::lysc_node_container)).actions
                }
                SchemaNodeKind::List => {
                    (*(self.raw as *mut ffi::lysc_node_list)).actions
                }
                _ => std::ptr::null_mut(),
            }
        };

        let node =
            unsafe { SchemaNode::from_raw_opt(self.context, rnode as *mut _) };
        Siblings::new(node)
    }

    /// Array of notifications.
    pub fn notifications(&self) -> impl Iterator<Item = SchemaNode<'a>> + 'a {
        let rnode = unsafe {
            match self.kind {
                SchemaNodeKind::Container => {
                    (*(self.raw as *mut ffi::lysc_node_container)).notifs
                }
                SchemaNodeKind::List => {
                    (*(self.raw as *mut ffi::lysc_node_list)).notifs
                }
                _ => std::ptr::null_mut(),
            }
        };

        let node =
            unsafe { SchemaNode::from_raw_opt(self.context, rnode as *mut _) };
        Siblings::new(node)
    }

    /// RPC's input. Returns a tuple containing the following:
    /// * Iterator over the input child nodes;
    /// * Input's list of must restrictions.
    pub fn input(
        &self,
    ) -> Option<(Siblings<'a, SchemaNode<'a>>, Array<'a, SchemaStmtMust<'a>>)>
    {
        match self.kind {
            SchemaNodeKind::Rpc | SchemaNodeKind::Action => {
                let raw = self.raw as *mut ffi::lysc_node_action;
                let input = unsafe { (*raw).input };
                let rnode = input.child;
                let rmusts = input.musts;

                let node =
                    unsafe { SchemaNode::from_raw_opt(self.context, rnode) };
                let nodes = Siblings::new(node);
                let ptr_size = mem::size_of::<ffi::lysc_must>();
                let musts = Array::new(self.context, rmusts, ptr_size);
                Some((nodes, musts))
            }
            _ => None,
        }
    }

    /// RPC's output. Returns a tuple containing the following:
    /// * Iterator over the output child nodes;
    /// * Output's list of must restrictions.
    pub fn output(
        &self,
    ) -> Option<(Siblings<'a, SchemaNode<'a>>, Array<'a, SchemaStmtMust<'a>>)>
    {
        match self.kind {
            SchemaNodeKind::Rpc | SchemaNodeKind::Action => {
                let raw = self.raw as *mut ffi::lysc_node_action;
                let output = unsafe { (*raw).output };
                let rnode = output.child;
                let rmusts = output.musts;

                let node =
                    unsafe { SchemaNode::from_raw_opt(self.context, rnode) };
                let nodes = Siblings::new(node);
                let ptr_size = mem::size_of::<ffi::lysc_must>();
                let musts = Array::new(self.context, rmusts, ptr_size);
                Some((nodes, musts))
            }
            _ => None,
        }
    }

    /// Returns an iterator over the ancestor schema nodes.
    pub fn ancestors(&self) -> Ancestors<'a, SchemaNode<'a>> {
        let parent = self.parent();
        Ancestors::new(parent)
    }

    /// Returns an iterator over this schema node and its ancestors.
    pub fn inclusive_ancestors(&self) -> Ancestors<'a, SchemaNode<'a>> {
        Ancestors::new(Some(self.clone()))
    }

    /// Returns an iterator over the sibling schema nodes.
    pub fn siblings(&self) -> Siblings<'a, SchemaNode<'a>> {
        let sibling = self.next_sibling();
        Siblings::new(sibling)
    }

    /// Returns an iterator over this schema node and its siblings.
    pub fn inclusive_siblings(&self) -> Siblings<'a, SchemaNode<'a>> {
        Siblings::new(Some(self.clone()))
    }

    /// Returns an iterator over the child schema nodes, excluding action and
    /// notification nodes.
    pub fn children(&self) -> Siblings<'a, SchemaNode<'a>> {
        let child = self.first_child();
        Siblings::new(child)
    }

    /// Returns an iterator over all child schema nodes, including action and
    /// notification nodes.
    pub fn all_children(&self) -> impl Iterator<Item = SchemaNode<'a>> {
        let child = self.first_child();
        Siblings::new(child)
            .chain(self.actions())
            .chain(self.notifications())
    }

    /// Returns an iterator over all child schema nodes. The iteration behavior
    /// is customizable using the provided `flags` option.
    pub fn children2(
        &self,
        flags: IterSchemaFlags,
    ) -> impl Iterator<Item = SchemaNode<'a>> {
        Getnext::new(flags, Some(self.clone()), None)
    }

    /// Returns an iterator over all elements in the schema tree (depth-first
    /// search algorithm).
    pub fn traverse(&self) -> Traverse<'a, SchemaNode<'a>> {
        Traverse::new(self.clone())
    }

    /// Returns an iterator over the keys of the list.
    pub fn list_keys(&self) -> impl Iterator<Item = SchemaNode<'a>> {
        self.children().filter(|snode| snode.is_list_key())
    }

    /// Set a schema private pointer to a user pointer.
    ///
    /// # Safety
    ///
    /// The caller must ensure that the provided pointer is valid.
    pub unsafe fn set_private(&self, ptr: *mut c_void) {
        (*self.raw).priv_ = ptr;
    }

    /// Get private user data, not used by libyang.
    pub fn get_private(&self) -> Option<*mut c_void> {
        let priv_ = unsafe { (*self.raw).priv_ };
        if priv_.is_null() {
            None
        } else {
            Some(priv_)
        }
    }

    /// Returns the name of the leaf(-list) type as written in the module,
    /// prefix included (e.g. "yang:timestamp").
    ///
    /// Unlike [`SchemaLeafType::typedef_name`], this tells apart a typedef
    /// that doesn't restrict its base type, which libyang compiles to the same
    /// type as the base.
    ///
    /// Returns `None` unless the context was created with
    /// [`ContextFlags::SET_PRIV_PARSED`].
    pub fn parsed_type_name(&self) -> Option<&'a str> {
        // Without this option, the private pointer holds user data, if any.
        let options = self.context.get_options();
        if !options.contains(ContextFlags::SET_PRIV_PARSED) {
            return None;
        }

        let lysp = self.get_private()?;
        let name = unsafe {
            match self.kind() {
                SchemaNodeKind::Leaf => {
                    (*(lysp as *const ffi::lysp_node_leaf)).type_.name
                }
                SchemaNodeKind::LeafList => {
                    (*(lysp as *const ffi::lysp_node_leaflist)).type_.name
                }
                _ => return None,
            }
        };
        char_ptr_to_opt_str(name)
    }
}

unsafe impl<'a> Binding<'a> for SchemaNode<'a> {
    type CType = ffi::lysc_node;
    type Container = Context;

    unsafe fn from_raw(
        context: &'a Context,
        raw: *mut ffi::lysc_node,
    ) -> SchemaNode<'a> {
        let nodetype = unsafe { (*raw).nodetype } as u32;
        let kind = match nodetype {
            ffi::LYS_CONTAINER => SchemaNodeKind::Container,
            ffi::LYS_CASE => SchemaNodeKind::Case,
            ffi::LYS_CHOICE => SchemaNodeKind::Choice,
            ffi::LYS_LEAF => SchemaNodeKind::Leaf,
            ffi::LYS_LEAFLIST => SchemaNodeKind::LeafList,
            ffi::LYS_LIST => SchemaNodeKind::List,
            ffi::LYS_ANYXML => SchemaNodeKind::AnyXml,
            ffi::LYS_ANYDATA => SchemaNodeKind::AnyData,
            ffi::LYS_ACTION => SchemaNodeKind::Action,
            ffi::LYS_RPC => SchemaNodeKind::Rpc,
            ffi::LYS_INPUT => SchemaNodeKind::Input,
            ffi::LYS_OUTPUT => SchemaNodeKind::Output,
            ffi::LYS_NOTIF => SchemaNodeKind::Notification,
            _ => panic!("unknown node type"),
        };
        SchemaNode { context, raw, kind }
    }
}

impl<'a> NodeIterable<'a> for SchemaNode<'a> {
    fn parent(&self) -> Option<SchemaNode<'a>> {
        let rparent = unsafe { (*self.raw).parent };
        unsafe { SchemaNode::from_raw_opt(self.context, rparent) }
    }

    fn next_sibling(&self) -> Option<SchemaNode<'a>> {
        let rnext = unsafe { (*self.raw).next };
        unsafe { SchemaNode::from_raw_opt(self.context, rnext) }
    }

    fn first_child(&self) -> Option<SchemaNode<'a>> {
        let rchild = unsafe { ffi::lysc_node_child(&*self.raw) };
        unsafe { SchemaNode::from_raw_opt(self.context, rchild as *mut _) }
    }
}

impl PartialEq for SchemaNode<'_> {
    fn eq(&self, other: &SchemaNode<'_>) -> bool {
        self.raw == other.raw
    }
}

unsafe impl Send for SchemaNode<'_> {}
unsafe impl Sync for SchemaNode<'_> {}

// ===== impl SchemaStmtMust =====

impl<'a> SchemaStmtMust<'a> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the must statement.
    pub fn as_raw(&self) -> *mut ffi::lysc_must {
        self.raw
    }

    /// XPath condition.
    pub fn condition(&self) -> &str {
        char_ptr_to_str(unsafe { ffi::lyxp_get_expr((*self.raw).cond) })
    }

    /// Evaluates the condition for a data node, an instance of the schema
    /// node the constraint belongs to.
    pub fn evaluate(&self, dnode: &DataNodeRef<'_>) -> Result<bool> {
        let module = dnode.schema().module().raw;
        unsafe {
            eval_condition(
                self.context,
                dnode.raw(),
                data_root(dnode.raw()),
                module,
                (*self.raw).cond,
                (*self.raw).prefixes,
            )
        }
    }

    /// Returns the schema nodes accessed by the condition, when evaluated for
    /// the given schema node, the one the constraint belongs to.
    pub fn atoms(&self, snode: &SchemaNode<'a>) -> Result<Vec<SchemaNode<'a>>> {
        unsafe {
            expr_atoms(
                self.context,
                snode.raw,
                snode,
                (*self.raw).cond,
                (*self.raw).prefixes,
            )
        }
    }

    /// description substatement.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// reference substatement.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }

    /// error-message substatement.
    pub fn error_msg(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).emsg })
    }

    /// error-app-tag substatement.
    pub fn error_apptag(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).eapptag })
    }
}

unsafe impl<'a> Binding<'a> for SchemaStmtMust<'a> {
    type CType = ffi::lysc_must;
    type Container = Context;

    unsafe fn from_raw(
        context: &'a Context,
        raw: *mut ffi::lysc_must,
    ) -> SchemaStmtMust<'a> {
        SchemaStmtMust { context, raw }
    }
}

unsafe impl Send for SchemaStmtMust<'_> {}
unsafe impl Sync for SchemaStmtMust<'_> {}

// ===== impl SchemaStmtWhen =====

impl<'a> SchemaStmtWhen<'a> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the when statement.
    pub fn as_raw(&self) -> *mut ffi::lysc_when {
        self.raw
    }

    /// XPath condition.
    pub fn condition(&self) -> &str {
        char_ptr_to_str(unsafe { ffi::lyxp_get_expr((*self.raw).cond) })
    }

    /// Schema node of the context node of the condition: the node the
    /// statement belongs to, the closest data node containing a choice or
    /// case, or the target of an augment. None for top-level nodes of
    /// choices, cases and augments.
    pub fn context_node(&self) -> Option<SchemaNode<'a>> {
        let context = unsafe { (*self.raw).context };
        unsafe { SchemaNode::from_raw_opt(self.context, context) }
    }

    /// Returns the schema nodes accessed by the condition, when evaluated for
    /// the given schema node, one of those the statement belongs to.
    ///
    /// The condition is evaluated from its context node. The schema node gives
    /// the module its unprefixed names belong to, which isn't necessarily the
    /// module of the context node (e.g. in an augment of another module).
    pub fn atoms(&self, snode: &SchemaNode<'a>) -> Result<Vec<SchemaNode<'a>>> {
        unsafe {
            expr_atoms(
                self.context,
                (*self.raw).context,
                snode,
                (*self.raw).cond,
                (*self.raw).prefixes,
            )
        }
    }

    /// description substatement.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// reference substatement.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }
}

unsafe impl<'a> Binding<'a> for SchemaStmtWhen<'a> {
    type CType = *mut ffi::lysc_when;
    type Container = Context;

    unsafe fn from_raw(
        context: &'a Context,
        raw: *mut *mut ffi::lysc_when,
    ) -> SchemaStmtWhen<'a> {
        let raw = unsafe { *raw };
        SchemaStmtWhen { context, raw }
    }
}

unsafe impl Send for SchemaStmtWhen<'_> {}
unsafe impl Sync for SchemaStmtWhen<'_> {}

// ===== impl SchemaLeafType =====

impl<'a> SchemaLeafType<'a> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the leaf type.
    pub fn as_raw(&self) -> *mut ffi::lysc_type {
        self.raw
    }

    /// Returns the resolved base type.
    pub fn base_type(&self) -> DataValueType {
        let base_type = unsafe { (*self.raw).basetype };
        DataValueType::from_u32(base_type).unwrap()
    }

    /// Returns the typedef name if it exists.
    pub fn typedef_name(&self) -> Option<String> {
        let typedef = unsafe { (*self.raw).name };
        char_ptr_to_opt_string(typedef, false)
    }

    /// Returns the real type of the leafref, corresponding to the first
    /// non-leafref in a possible chain of leafrefs.
    pub fn leafref_real_type(&self) -> Option<SchemaLeafType<'a>> {
        if self.base_type() != DataValueType::LeafRef {
            return None;
        }

        let leafref = self.raw as *mut ffi::lysc_type_leafref;
        let real_type = unsafe { (*leafref).realtype };
        let ltype =
            unsafe { SchemaLeafType::from_raw(self.context, real_type) };
        Some(ltype)
    }

    /// Returns the range restriction of an integer or decimal64 type, if any.
    pub fn range(&self) -> Option<SchemaRange<'a>> {
        let (raw, unsigned) = unsafe {
            match self.base_type() {
                DataValueType::Int8
                | DataValueType::Int16
                | DataValueType::Int32
                | DataValueType::Int64 => {
                    ((*(self.raw as *const ffi::lysc_type_num)).range, false)
                }
                DataValueType::Uint8
                | DataValueType::Uint16
                | DataValueType::Uint32
                | DataValueType::Uint64 => {
                    ((*(self.raw as *const ffi::lysc_type_num)).range, true)
                }
                DataValueType::Dec64 => {
                    ((*(self.raw as *const ffi::lysc_type_dec)).range, false)
                }
                _ => return None,
            }
        };
        SchemaRange::new(raw, unsigned)
    }

    /// Returns the length restriction of a string or binary type, if any.
    pub fn length(&self) -> Option<SchemaRange<'a>> {
        let raw = unsafe {
            match self.base_type() {
                DataValueType::String => {
                    (*(self.raw as *const ffi::lysc_type_str)).length
                }
                DataValueType::Binary => {
                    (*(self.raw as *const ffi::lysc_type_bin)).length
                }
                _ => return None,
            }
        };
        SchemaRange::new(raw, true)
    }

    /// Returns the number of fraction digits of a decimal64 type.
    pub fn fraction_digits(&self) -> Option<u8> {
        if self.base_type() != DataValueType::Dec64 {
            return None;
        }
        let dec = self.raw as *const ffi::lysc_type_dec;
        Some(unsafe { (*dec).fraction_digits })
    }

    /// Returns the pattern restrictions of a string type.
    pub fn patterns(&self) -> impl Iterator<Item = SchemaPattern<'a>> + 'a {
        let patterns = match self.base_type() {
            DataValueType::String => unsafe {
                (*(self.raw as *const ffi::lysc_type_str)).patterns
            },
            _ => std::ptr::null_mut(),
        };
        let context = self.context;
        unsafe { ly_array(patterns) }
            .iter()
            .map(move |pattern| unsafe {
                SchemaPattern::from_raw(context, *pattern)
            })
    }

    /// Returns the members of an enumeration type.
    pub fn enums(&self) -> impl Iterator<Item = SchemaEnum<'a>> + 'a {
        let enums = match self.base_type() {
            DataValueType::Enum => unsafe {
                (*(self.raw as *const ffi::lysc_type_enum)).enums
            },
            _ => std::ptr::null_mut(),
        };
        let context = self.context;
        unsafe { ly_array(enums) }.iter().map(move |item| unsafe {
            SchemaEnum::from_raw(context, item as *const _ as *mut _)
        })
    }

    /// Returns the members of a bits type.
    pub fn bits(&self) -> impl Iterator<Item = SchemaBit<'a>> + 'a {
        let bits = match self.base_type() {
            DataValueType::Bits => unsafe {
                (*(self.raw as *const ffi::lysc_type_bits)).bits
            },
            _ => std::ptr::null_mut(),
        };
        let context = self.context;
        unsafe { ly_array(bits) }.iter().map(move |item| unsafe {
            SchemaBit::from_raw(context, item as *const _ as *mut _)
        })
    }

    /// Returns the base identities of an identityref type. Its values are the
    /// identities derived from all of them.
    pub fn identity_bases(
        &self,
    ) -> impl Iterator<Item = SchemaIdentity<'a>> + 'a {
        let bases = match self.base_type() {
            DataValueType::IdentityRef => unsafe {
                (*(self.raw as *const ffi::lysc_type_identityref)).bases
            },
            _ => std::ptr::null_mut(),
        };
        let context = self.context;
        unsafe { ly_array(bases) }.iter().map(move |base| unsafe {
            SchemaIdentity::from_raw(context, *base)
        })
    }

    /// Returns the member types of a union type.
    pub fn union_types(&self) -> impl Iterator<Item = SchemaLeafType<'a>> + 'a {
        let types = match self.base_type() {
            DataValueType::Union => unsafe {
                (*(self.raw as *const ffi::lysc_type_union)).types
            },
            _ => std::ptr::null_mut(),
        };
        let context = self.context;
        unsafe { ly_array(types) }.iter().map(move |ltype| unsafe {
            SchemaLeafType::from_raw(context, *ltype)
        })
    }
}

unsafe impl<'a> Binding<'a> for SchemaLeafType<'a> {
    type CType = ffi::lysc_type;
    type Container = Context;

    unsafe fn from_raw(
        context: &'a Context,
        raw: *mut ffi::lysc_type,
    ) -> SchemaLeafType<'a> {
        SchemaLeafType { context, raw }
    }
}

unsafe impl Send for SchemaLeafType<'_> {}
unsafe impl Sync for SchemaLeafType<'_> {}

// ===== impl SchemaRange =====

impl<'a> SchemaRange<'a> {
    fn new(
        raw: *mut ffi::lysc_range,
        unsigned: bool,
    ) -> Option<SchemaRange<'a>> {
        (!raw.is_null()).then_some(SchemaRange {
            raw,
            unsigned,
            _marker: std::marker::PhantomData,
        })
    }

    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the range.
    pub fn as_raw(&self) -> *mut ffi::lysc_range {
        self.raw
    }

    /// Returns the intervals allowed by the restriction, in ascending order.
    ///
    /// The bounds of signed and unsigned 64-bit types alike fit in `i128`.
    /// The bounds of decimal64 types are scaled by 10^fraction-digits, as
    /// libyang stores them.
    pub fn intervals(&self) -> Vec<(i128, i128)> {
        let parts = unsafe { ly_array((*self.raw).parts) };
        parts
            .iter()
            .map(|part| unsafe {
                match self.unsigned {
                    true => (
                        part.__bindgen_anon_1.min_u64 as i128,
                        part.__bindgen_anon_2.max_u64 as i128,
                    ),
                    false => (
                        part.__bindgen_anon_1.min_64 as i128,
                        part.__bindgen_anon_2.max_64 as i128,
                    ),
                }
            })
            .collect()
    }

    /// description substatement.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// reference substatement.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }

    /// error-message substatement.
    pub fn error_msg(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).emsg })
    }

    /// error-app-tag substatement.
    pub fn error_apptag(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).eapptag })
    }
}

unsafe impl Send for SchemaRange<'_> {}
unsafe impl Sync for SchemaRange<'_> {}

// ===== impl SchemaPattern =====

impl SchemaPattern<'_> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the pattern.
    pub fn as_raw(&self) -> *mut ffi::lysc_pattern {
        self.raw
    }

    /// Returns the regular expression, in the XML Schema syntax.
    pub fn expr(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).expr })
    }

    /// Returns whether the pattern has the "invert-match" modifier, so that
    /// values must not match it.
    pub fn is_inverted(&self) -> bool {
        unsafe { (*self.raw).inverted() != 0 }
    }

    /// description substatement.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// reference substatement.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }

    /// error-message substatement.
    pub fn error_msg(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).emsg })
    }

    /// error-app-tag substatement.
    pub fn error_apptag(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).eapptag })
    }
}

unsafe impl<'a> Binding<'a> for SchemaPattern<'a> {
    type CType = ffi::lysc_pattern;
    type Container = Context;

    unsafe fn from_raw(
        _context: &'a Context,
        raw: *mut ffi::lysc_pattern,
    ) -> SchemaPattern<'a> {
        SchemaPattern {
            raw,
            _marker: std::marker::PhantomData,
        }
    }
}

unsafe impl Send for SchemaPattern<'_> {}
unsafe impl Sync for SchemaPattern<'_> {}

// ===== impl SchemaEnum =====

impl SchemaEnum<'_> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the enumeration member.
    pub fn as_raw(&self) -> *mut ffi::lysc_type_bitenum_item {
        self.raw
    }

    /// Name of the member.
    pub fn name(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).name })
    }

    /// Value of the member.
    pub fn value(&self) -> i32 {
        unsafe { (*self.raw).__bindgen_anon_1.value }
    }

    /// description substatement.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// reference substatement.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }

    /// Returns whether the member's status is "deprecated".
    pub fn is_status_deprecated(&self) -> bool {
        unsafe { (*self.raw).flags as u32 & ffi::LYS_STATUS_DEPRC != 0 }
    }

    /// Returns whether the member's status is "obsolete".
    pub fn is_status_obsolete(&self) -> bool {
        unsafe { (*self.raw).flags as u32 & ffi::LYS_STATUS_OBSLT != 0 }
    }
}

unsafe impl<'a> Binding<'a> for SchemaEnum<'a> {
    type CType = ffi::lysc_type_bitenum_item;
    type Container = Context;

    unsafe fn from_raw(
        _context: &'a Context,
        raw: *mut ffi::lysc_type_bitenum_item,
    ) -> SchemaEnum<'a> {
        SchemaEnum {
            raw,
            _marker: std::marker::PhantomData,
        }
    }
}

unsafe impl Send for SchemaEnum<'_> {}
unsafe impl Sync for SchemaEnum<'_> {}

// ===== impl SchemaBit =====

impl SchemaBit<'_> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the bits member.
    pub fn as_raw(&self) -> *mut ffi::lysc_type_bitenum_item {
        self.raw
    }

    /// Name of the member.
    pub fn name(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).name })
    }

    /// Position of the member.
    pub fn position(&self) -> u32 {
        unsafe { (*self.raw).__bindgen_anon_1.position }
    }

    /// description substatement.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// reference substatement.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }

    /// Returns whether the member's status is "deprecated".
    pub fn is_status_deprecated(&self) -> bool {
        unsafe { (*self.raw).flags as u32 & ffi::LYS_STATUS_DEPRC != 0 }
    }

    /// Returns whether the member's status is "obsolete".
    pub fn is_status_obsolete(&self) -> bool {
        unsafe { (*self.raw).flags as u32 & ffi::LYS_STATUS_OBSLT != 0 }
    }
}

unsafe impl<'a> Binding<'a> for SchemaBit<'a> {
    type CType = ffi::lysc_type_bitenum_item;
    type Container = Context;

    unsafe fn from_raw(
        _context: &'a Context,
        raw: *mut ffi::lysc_type_bitenum_item,
    ) -> SchemaBit<'a> {
        SchemaBit {
            raw,
            _marker: std::marker::PhantomData,
        }
    }
}

unsafe impl Send for SchemaBit<'_> {}
unsafe impl Sync for SchemaBit<'_> {}

// ===== impl SchemaIdentity =====

impl<'a> SchemaIdentity<'a> {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the identity.
    pub fn as_raw(&self) -> *mut ffi::lysc_ident {
        self.raw
    }

    /// Name of the identity.
    pub fn name(&self) -> &str {
        char_ptr_to_str(unsafe { (*self.raw).name })
    }

    /// Module defining the identity.
    pub fn module(&self) -> SchemaModule<'a> {
        let module = unsafe { (*self.raw).module };
        unsafe { SchemaModule::from_raw(self.context, module) }
    }

    /// description substatement.
    pub fn description(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).dsc })
    }

    /// reference substatement.
    pub fn reference(&self) -> Option<&str> {
        char_ptr_to_opt_str(unsafe { (*self.raw).ref_ })
    }

    /// Returns the identities derived directly from this one.
    pub fn derived(&self) -> impl Iterator<Item = SchemaIdentity<'a>> + 'a {
        let context = self.context;
        unsafe { ly_array((*self.raw).derived) }.iter().map(
            move |ident| unsafe { SchemaIdentity::from_raw(context, *ident) },
        )
    }

    /// Returns whether the identity's "if-feature" statements, if any, are
    /// satisfied by the enabled features. Disabled identities can't be used
    /// as values.
    pub fn is_enabled(&self) -> bool {
        let ret = unsafe { ffi::lys_identity_iffeature_value(self.raw) };
        ret == ffi::LY_ERR::LY_SUCCESS
    }

    /// Returns whether the identity's status is "deprecated".
    pub fn is_status_deprecated(&self) -> bool {
        unsafe { (*self.raw).flags as u32 & ffi::LYS_STATUS_DEPRC != 0 }
    }

    /// Returns whether the identity's status is "obsolete".
    pub fn is_status_obsolete(&self) -> bool {
        unsafe { (*self.raw).flags as u32 & ffi::LYS_STATUS_OBSLT != 0 }
    }
}

impl PartialEq for SchemaIdentity<'_> {
    fn eq(&self, other: &SchemaIdentity<'_>) -> bool {
        self.raw == other.raw
    }
}

unsafe impl<'a> Binding<'a> for SchemaIdentity<'a> {
    type CType = ffi::lysc_ident;
    type Container = Context;

    unsafe fn from_raw(
        context: &'a Context,
        raw: *mut ffi::lysc_ident,
    ) -> SchemaIdentity<'a> {
        SchemaIdentity { context, raw }
    }
}

unsafe impl Send for SchemaIdentity<'_> {}
unsafe impl Sync for SchemaIdentity<'_> {}

// ===== impl SchemaExtInstance =====

impl SchemaExtInstance {
    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the extension instance.
    pub fn as_raw(&self) -> *mut ffi::lysc_ext_instance {
        self.raw
    }

    /// Returns the optional extension's argument.
    pub fn argument(&self) -> Option<String> {
        let argument = unsafe { (*self.raw).argument };
        char_ptr_to_opt_string(argument, false)
    }
}

unsafe impl<'a> Binding<'a> for SchemaExtInstance {
    type CType = ffi::lysc_ext_instance;
    type Container = Context;

    unsafe fn from_raw(
        _context: &'a Context,
        raw: *mut ffi::lysc_ext_instance,
    ) -> SchemaExtInstance {
        SchemaExtInstance { raw }
    }
}

unsafe impl Send for SchemaExtInstance {}
unsafe impl Sync for SchemaExtInstance {}

// ===== impl DataValue =====

impl DataValue {
    pub(crate) unsafe fn from_raw(
        context: &Context,
        raw: *const ffi::lyd_value,
    ) -> DataValue {
        let rtype = (*(*raw).realtype).basetype;
        match rtype {
            ffi::LY_DATA_TYPE::LY_TYPE_UINT8 => {
                let value = (*raw).__bindgen_anon_1.uint8;
                DataValue::Uint8(value)
            }
            ffi::LY_DATA_TYPE::LY_TYPE_UINT16 => {
                let value = (*raw).__bindgen_anon_1.uint16;
                DataValue::Uint16(value)
            }
            ffi::LY_DATA_TYPE::LY_TYPE_UINT32 => {
                let value = (*raw).__bindgen_anon_1.uint32;
                DataValue::Uint32(value)
            }
            ffi::LY_DATA_TYPE::LY_TYPE_UINT64 => {
                let value = (*raw).__bindgen_anon_1.uint64;
                DataValue::Uint64(value)
            }
            ffi::LY_DATA_TYPE::LY_TYPE_BOOL => {
                let value = (*raw).__bindgen_anon_1.boolean != 0;
                DataValue::Bool(value)
            }
            ffi::LY_DATA_TYPE::LY_TYPE_INT8 => {
                let value = (*raw).__bindgen_anon_1.int8;
                DataValue::Int8(value)
            }
            ffi::LY_DATA_TYPE::LY_TYPE_INT16 => {
                let value = (*raw).__bindgen_anon_1.int16;
                DataValue::Int16(value)
            }
            ffi::LY_DATA_TYPE::LY_TYPE_INT32 => {
                let value = (*raw).__bindgen_anon_1.int32;
                DataValue::Int32(value)
            }
            ffi::LY_DATA_TYPE::LY_TYPE_INT64 => {
                let value = (*raw).__bindgen_anon_1.int64;
                DataValue::Int64(value)
            }
            _ => {
                let mut canonical = (*raw)._canonical;
                if canonical.is_null() {
                    canonical = ffi::lyd_value_get_canonical(context.raw, raw);
                }
                DataValue::Other(char_ptr_to_string(canonical, false))
            }
        }
    }
}

// ===== helper functions =====

/// Evaluates a compiled condition (of a must or when statement) to a boolean.
pub(crate) unsafe fn eval_condition(
    context: &Context,
    ctx_node: *mut ffi::lyd_node,
    root: *mut ffi::lyd_node,
    module: *mut ffi::lys_module,
    cond: *mut ffi::lyxp_expr,
    prefixes: *mut ffi::lysc_prefix,
) -> Result<bool> {
    let mut result = 0;
    let ret = unsafe {
        ffi::lyd_eval_xpath4(
            ctx_node,
            root,
            module,
            ffi::lyxp_get_expr(cond),
            ffi::LY_VALUE_FORMAT::LY_VALUE_SCHEMA_RESOLVED,
            prefixes as *mut c_void,
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut result,
        )
    };
    if ret != ffi::LY_ERR::LY_SUCCESS {
        return Err(Error::new(context));
    }
    Ok(result != 0)
}

/// Returns the schema nodes accessed by a compiled condition (of a must or when
/// statement) of the given schema node. A null context node stands for the root
/// node.
unsafe fn expr_atoms<'a>(
    context: &'a Context,
    ctx_node: *const ffi::lysc_node,
    snode: &SchemaNode<'a>,
    cond: *const ffi::lyxp_expr,
    prefixes: *const ffi::lysc_prefix,
) -> Result<Vec<SchemaNode<'a>>> {
    // Without this option, libyang looks up the children of an RPC or action
    // in its input, even for conditions of nodes in its output.
    let options = if snode.check_flag(ffi::LYS_IS_OUTPUT) {
        ffi::LYS_FIND_XP_OUTPUT
    } else {
        0
    };
    let mut set = std::ptr::null_mut();
    let ret = unsafe {
        ffi::lys_find_expr_atoms(
            ctx_node,
            snode.module().raw,
            cond,
            prefixes,
            options,
            &mut set,
        )
    };
    if ret != ffi::LY_ERR::LY_SUCCESS {
        return Err(Error::new(context));
    }
    let atoms = unsafe {
        let count = (*set).count as usize;
        let snodes = (*set).__bindgen_anon_1.snodes;
        (0..count)
            .map(|index| SchemaNode::from_raw(context, *snodes.add(index)))
            .collect()
    };
    unsafe { ffi::ly_set_free(set, None) };
    Ok(atoms)
}

/// Returns the first top-level node of the data tree holding a node.
pub(crate) unsafe fn data_root(node: *mut ffi::lyd_node) -> *mut ffi::lyd_node {
    unsafe {
        let mut node = node;
        while !(*node).parent.is_null() {
            node = (*node).parent as *mut _;
        }
        ffi::lyd_first_sibling(node)
    }
}
