//
// Copyright (c) The yang-rs Core Contributors
//
// SPDX-License-Identifier: MIT
//

//! YANG context.

use bitflags::bitflags;
use std::collections::HashMap;
use std::ffi::CString;
use std::mem::ManuallyDrop;
use std::os::raw::{c_char, c_void};
use std::path::Path;
use std::slice;
use std::sync::{Mutex, Once};

use crate::data::DataFormat;
use crate::error::{Error, Result};
use crate::iter::{SchemaModules, Set};
use crate::schema::{SchemaInputFormat, SchemaModule, SchemaNode};
use crate::{logging, utils::*};
use libyang5_sys as ffi;

/// Context of the YANG schemas.
///
/// [Official C documentation]
///
/// [Official C documentation]: https://netopeer.liberouter.org/doc/libyang/master/html/howto_context.html
pub struct Context {
    pub(crate) raw: *mut ffi::ly_ctx,
    // Closure retrieving missing modules, which libyang may call as long as
    // the context exists.
    importer: Option<Box<Mutex<ModuleImporter>>>,
}

/// Module (or submodule) missing from the context, requested from the closure
/// set with `Context::set_module_importer()`.
#[derive(Clone, Copy, Debug)]
pub struct ModuleImportRequest<'a> {
    pub module_name: &'a str,
    /// Requested module revision, if not the latest one.
    pub module_revision: Option<&'a str>,
    /// Requested submodule of the module, if any.
    pub submodule_name: Option<&'a str>,
    /// Requested submodule revision, if not the latest one.
    pub submodule_revision: Option<&'a str>,
}

type ModuleImporter = Box<
    dyn FnMut(&ModuleImportRequest<'_>) -> Option<(SchemaInputFormat, String)>
        + Send,
>;

bitflags! {
    /// Options to change context behavior.
    pub struct ContextFlags: u32 {
        /// All the imported modules of the schema being parsed are implemented.
        const ALL_IMPLEMENTED = ffi::LY_CTX_ALL_IMPLEMENTED;

        /// Implement all imported modules "referenced" from an implemented
        /// module. Normally, leafrefs, augment and deviation targets are
        /// implemented as specified by YANG 1.1. In addition to this, implement
        /// any modules of nodes referenced by when and must conditions and by
        /// any default values. Generally, only if all these modules are
        /// implemented, the explicitly implemented modules can be properly
        /// used and instantiated in data.
        const REF_IMPLEMENTED = ffi::LY_CTX_REF_IMPLEMENTED;

        /// Do not internally implement ietf-yang-library module. This option
        /// cannot be changed on existing context.
        const NO_YANGLIBRARY = ffi::LY_CTX_NO_YANGLIBRARY;

        /// Do not search for schemas in context's searchdirs neither in current
        /// working directory.
        const DISABLE_SEARCHDIRS = ffi::LY_CTX_DISABLE_SEARCHDIRS;

        /// Do not automatically search for schemas in current working
        /// directory, which is by default searched automatically (despite not
        /// recursively).
        const DISABLE_SEARCHDIR_CWD = ffi::LY_CTX_DISABLE_SEARCHDIR_CWD;

        /// When searching for schema, prefer searchdirs instead of user callback.
        const PREFER_SEARCHDIRS = ffi::LY_CTX_PREFER_SEARCHDIRS;

        /// For all compiled schema nodes, set their private pointers to the
        /// corresponding parsed nodes, as required by
        /// [`SchemaNode::parsed_type_name`]. The private pointers must not be
        /// changed with [`SchemaNode::set_private`] then.
        ///
        /// [`SchemaNode::parsed_type_name`]: crate::schema::SchemaNode::parsed_type_name
        /// [`SchemaNode::set_private`]: crate::schema::SchemaNode::set_private
        const SET_PRIV_PARSED = ffi::LY_CTX_SET_PRIV_PARSED;
    }
}

/// Embedded module key containing the module/submodule name and optional
/// revision.
#[derive(Debug, Eq, Hash, PartialEq)]
pub struct EmbeddedModuleKey {
    mod_name: &'static str,
    mod_rev: Option<&'static str>,
    submod_name: Option<&'static str>,
    submod_rev: Option<&'static str>,
}

/// A hashmap containing embedded YANG modules.
pub type EmbeddedModules = HashMap<EmbeddedModuleKey, &'static str>;

/// Callback for retrieving missing included or imported models in a custom way.
pub type ModuleImportCb = unsafe extern "C" fn(
    mod_name: *const c_char,
    mod_rev: *const c_char,
    submod_name: *const c_char,
    submod_rev: *const c_char,
    user_data: *mut c_void,
    format: *mut ffi::LYS_INFORMAT::Type,
    module_data: *mut *const c_char,
    free_module_data: *mut ffi::ly_module_imp_data_free_clb,
) -> ffi::LY_ERR::Type;

// ===== impl Context =====

impl Context {
    /// Create libyang context.
    ///
    /// Context is used to hold all information about schemas. Usually, the
    /// application is supposed to work with a single context in which
    /// libyang is holding all schemas (and other internal information)
    /// according to which the data trees will be processed and validated.
    pub fn new(options: ContextFlags) -> Result<Context> {
        static INIT: Once = Once::new();
        let mut context = std::ptr::null_mut();
        let ctx_ptr = &mut context;

        // Initialization routine that is called only once when the first YANG
        // context is created.
        INIT.call_once(|| {
            // Disable automatic logging to stderr in order to give users more
            // control over the handling of errors.
            unsafe { ffi::ly_log_options(ffi::LY_LOSTORE_LAST) };
        });

        let ret = unsafe {
            ffi::ly_ctx_new(std::ptr::null(), options.bits(), ctx_ptr)
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            // Need to construct error structure by hand.
            return Err(Error {
                errcode: ret,
                msg: None,
                path: None,
                apptag: None,
            });
        }

        Ok(Context {
            raw: context,
            importer: None,
        })
    }

    /// Creates libyang context from a YANG Library
    /// [RFC 8525](https://datatracker.ietf.org/doc/html/rfc8525).
    pub fn new_from_yang_library_str<P: AsRef<Path>>(
        yang_library_data: &str,
        library_format: DataFormat,
        search_dir: P,
        options: ContextFlags,
    ) -> Result<Context> {
        static INIT: Once = Once::new();
        let mut context = std::ptr::null_mut();
        let ctx_ptr = &mut context;

        // Initialization routine that is called only once when the first YANG
        // context is created.
        INIT.call_once(|| {
            // Disable automatic logging to stderr in order to give users more
            // control over the handling of errors.
            unsafe { ffi::ly_log_options(ffi::LY_LOSTORE_LAST) };
        });

        let search_dir =
            CString::new(search_dir.as_ref().to_str().unwrap()).unwrap();
        let yang_library = CString::new(yang_library_data).unwrap();

        let ret = unsafe {
            ffi::ly_ctx_new_ylmem(
                search_dir.as_ptr(),
                yang_library.as_ptr(),
                library_format as u32,
                options.bits() as i32,
                ctx_ptr,
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            // Need to construct error structure by hand.
            return Err(Error {
                errcode: ret,
                msg: None,
                path: None,
                apptag: None,
            });
        }

        Ok(Context {
            raw: context,
            importer: None,
        })
    }

    /// Creates libyang context from a YANG Library
    /// [RFC 8525](https://datatracker.ietf.org/doc/html/rfc8525).
    pub fn new_from_yang_library_file<P: AsRef<Path>>(
        yang_library_file: P,
        library_format: DataFormat,
        search_dir: P,
        options: ContextFlags,
    ) -> Result<Context> {
        static INIT: Once = Once::new();
        let mut context = std::ptr::null_mut();
        let ctx_ptr = &mut context;

        // Initialization routine that is called only once when the first YANG
        // context is created.
        INIT.call_once(|| {
            // Disable automatic logging to stderr in order to give users more
            // control over the handling of errors.
            unsafe { ffi::ly_log_options(ffi::LY_LOSTORE_LAST) };
        });

        let search_dir =
            CString::new(search_dir.as_ref().to_str().unwrap()).unwrap();
        let yang_library =
            CString::new(yang_library_file.as_ref().to_str().unwrap()).unwrap();

        let ret = unsafe {
            ffi::ly_ctx_new_ylpath(
                search_dir.as_ptr(),
                yang_library.as_ptr(),
                library_format as u32,
                options.bits() as i32,
                ctx_ptr,
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            // Need to construct error structure by hand.
            return Err(Error {
                errcode: ret,
                msg: None,
                path: None,
                apptag: None,
            });
        }

        Ok(Context {
            raw: context,
            importer: None,
        })
    }

    /// Set the log level to [`ffi::LY_LOG_LEVEL::LY_LLDBG`]
    pub fn set_log_level_trace(&self) {
        logging::set_log_level_trace();
    }

    /// Set the log level to [`ffi::LY_LOG_LEVEL::LY_LLVRB`]
    pub fn set_log_level_debug(&self) {
        logging::set_log_level_debug();
    }

    /// Set the log level to [`ffi::LY_LOG_LEVEL::LY_LLWRN`]
    pub fn set_log_level_warn(&self) {
        logging::set_log_level_warn();
    }

    /// Set the log level to [`ffi::LY_LOG_LEVEL::LY_LLERR`]
    pub fn set_log_level_error(&self) {
        logging::set_log_level_error();
    }

    /// Initialize the logging callback.
    ///
    /// The callback can only be initialized once.
    pub fn init_logger<C>(
        &self,
        cb: C,
    ) -> std::result::Result<(), logging::LoggingCallbackAlreadySet>
    where
        C: logging::LogCallback,
    {
        logging::init_logger(cb)
    }

    /// Use the a default logger for logging.
    ///
    /// The callback can only be initialized once.
    pub fn init_default_logger(
        &self,
    ) -> std::result::Result<(), logging::LoggingCallbackAlreadySet> {
        self.init_logger(logging::DefaultLogger::default())
    }

    /// Returns a mutable raw pointer to the underlying C library representation
    /// of the libyang context.
    pub fn into_raw(self) -> *mut ffi::ly_ctx {
        ManuallyDrop::new(self).raw
    }

    /// Add the search path into libyang context.
    pub fn set_searchdir<P: AsRef<Path>>(
        &mut self,
        search_dir: P,
    ) -> Result<()> {
        let search_dir =
            CString::new(search_dir.as_ref().to_str().unwrap()).unwrap();
        let ret =
            unsafe { ffi::ly_ctx_set_searchdir(self.raw, search_dir.as_ptr()) };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self));
        }

        Ok(())
    }

    /// Clean the search path from the libyang context.
    ///
    /// To remove the recently added search path(s), use
    /// Context::unset_searchdir_last().
    pub fn unset_searchdir<P: AsRef<Path>>(
        &mut self,
        search_dir: P,
    ) -> Result<()> {
        let search_dir =
            CString::new(search_dir.as_ref().to_str().unwrap()).unwrap();
        let ret = unsafe {
            ffi::ly_ctx_unset_searchdir(self.raw, search_dir.as_ptr())
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self));
        }

        Ok(())
    }

    /// Clean all search paths from the libyang context.
    pub fn unset_searchdirs(&mut self) -> Result<()> {
        let ret =
            unsafe { ffi::ly_ctx_unset_searchdir(self.raw, std::ptr::null()) };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self));
        }

        Ok(())
    }

    /// Remove the least recently added search path(s) from the libyang context.
    ///
    /// To remove a specific search path by its value, use
    /// Context::unset_searchdir().
    pub fn unset_searchdir_last(&mut self, count: u32) -> Result<()> {
        let ret = unsafe { ffi::ly_ctx_unset_searchdir_last(self.raw, count) };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self));
        }

        Ok(())
    }

    /// Set hash map containing embedded YANG modules, which are loaded on
    /// demand.
    pub fn set_embedded_modules(&mut self, modules: &EmbeddedModules) {
        unsafe {
            ffi::ly_ctx_set_module_imp_clb(
                self.raw,
                Some(ly_module_import_cb),
                modules as *const _ as *mut c_void,
            )
        };
        self.importer = None;
    }

    /// Remove all embedded modules from the libyang context.
    pub fn unset_embedded_modules(&mut self) {
        unsafe {
            ffi::ly_ctx_set_module_imp_clb(self.raw, None, std::ptr::null_mut())
        };
        self.importer = None;
    }

    /// Set a closure retrieving the modules (or submodules) that are missing
    /// from the context when loading them, or when loaded modules import or
    /// include them, such as by downloading them from a server. The closure
    /// returns the module's data and its format, or None if the module isn't
    /// available.
    ///
    /// The closure is called before looking in the search directories, which
    /// are only used if it returns None. With
    /// `ContextFlags::PREFER_SEARCHDIRS`, it's only called for the modules
    /// not found in them.
    ///
    /// The closure replaces any embedded modules or callback set earlier. It
    /// can be removed with `unset_embedded_modules()`.
    pub fn set_module_importer<F>(&mut self, importer: F)
    where
        F: FnMut(
                &ModuleImportRequest<'_>,
            ) -> Option<(SchemaInputFormat, String)>
            + Send
            + 'static,
    {
        let importer: Box<Mutex<ModuleImporter>> =
            Box::new(Mutex::new(Box::new(importer)));
        unsafe {
            ffi::ly_ctx_set_module_imp_clb(
                self.raw,
                Some(module_importer_cb),
                &*importer as *const _ as *mut c_void,
            )
        };
        self.importer = Some(importer);
    }

    /// Set missing include or import module callback. It is meant to be used
    /// when the models are not locally available (such as when downloading
    /// modules from a NETCONF server), it should not be required in other
    /// cases.
    pub unsafe fn set_module_import_callback(
        &mut self,
        module_import_cb: ModuleImportCb,
        user_data: *mut c_void,
    ) {
        unsafe {
            ffi::ly_ctx_set_module_imp_clb(
                self.raw,
                Some(module_import_cb),
                user_data,
            )
        };
        self.importer = None;
    }

    /// Get the currently set context's options.
    pub fn get_options(&self) -> ContextFlags {
        let options = unsafe { ffi::ly_ctx_get_options(self.raw) };
        ContextFlags::from_bits_truncate(options)
    }

    /// Set some of the context's options.
    pub fn set_options(&mut self, options: ContextFlags) -> Result<()> {
        let ret = unsafe { ffi::ly_ctx_set_options(self.raw, options.bits()) };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self));
        }

        Ok(())
    }

    /// Unset some of the context's options.
    pub fn unset_options(&mut self, options: ContextFlags) -> Result<()> {
        let ret =
            unsafe { ffi::ly_ctx_unset_options(self.raw, options.bits()) };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self));
        }

        Ok(())
    }

    /// Get current ID of the modules set.
    pub fn get_module_set_id(&self) -> u16 {
        unsafe { ffi::ly_ctx_get_change_count(self.raw) }
    }

    /// Get YANG module of the given name and revision.
    ///
    /// If the revision is not specified, the schema with no revision is
    /// returned (if it is present in the context).
    pub fn get_module(
        &self,
        name: &str,
        revision: Option<&str>,
    ) -> Option<SchemaModule<'_>> {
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
            ffi::ly_ctx_get_module(self.raw, name.as_ptr(), revision_ptr)
        };
        if module.is_null() {
            return None;
        }

        Some(unsafe { SchemaModule::from_raw(self, module) })
    }

    /// Get the latest revision of the YANG module specified by its name.
    ///
    /// YANG modules with no revision are supposed to be the oldest one.
    pub fn get_module_latest(&self, name: &str) -> Option<SchemaModule<'_>> {
        let name = CString::new(name).unwrap();
        let module =
            unsafe { ffi::ly_ctx_get_module_latest(self.raw, name.as_ptr()) };
        if module.is_null() {
            return None;
        }

        Some(unsafe { SchemaModule::from_raw(self, module) })
    }

    /// Get the (only) implemented YANG module specified by its name.
    pub fn get_module_implemented(
        &self,
        name: &str,
    ) -> Option<SchemaModule<'_>> {
        let name = CString::new(name).unwrap();
        let module = unsafe {
            ffi::ly_ctx_get_module_implemented(self.raw, name.as_ptr())
        };
        if module.is_null() {
            return None;
        }

        Some(unsafe { SchemaModule::from_raw(self, module) })
    }

    /// YANG module of the given namespace and revision.
    ///
    /// If the revision is not specified, the schema with no revision is
    /// returned (if it is present in the context).
    pub fn get_module_ns(
        &self,
        ns: &str,
        revision: Option<&str>,
    ) -> Option<SchemaModule<'_>> {
        let ns = CString::new(ns).unwrap();
        let revision_cstr;

        let revision_ptr = match revision {
            Some(revision) => {
                revision_cstr = CString::new(revision).unwrap();
                revision_cstr.as_ptr()
            }
            None => std::ptr::null(),
        };

        let module = unsafe {
            ffi::ly_ctx_get_module_ns(self.raw, ns.as_ptr(), revision_ptr)
        };
        if module.is_null() {
            return None;
        }

        Some(unsafe { SchemaModule::from_raw(self, module) })
    }

    /// Get the latest revision of the YANG module specified by its namespace.
    ///
    /// YANG modules with no revision are supposed to be the oldest one.
    pub fn get_module_latest_ns(&self, ns: &str) -> Option<SchemaModule<'_>> {
        let ns = CString::new(ns).unwrap();
        let module =
            unsafe { ffi::ly_ctx_get_module_latest_ns(self.raw, ns.as_ptr()) };
        if module.is_null() {
            return None;
        }

        Some(unsafe { SchemaModule::from_raw(self, module) })
    }

    /// Get the (only) implemented YANG module specified by its namespace.
    pub fn get_module_implemented_ns(
        &self,
        ns: &str,
    ) -> Option<SchemaModule<'_>> {
        let ns = CString::new(ns).unwrap();
        let module = unsafe {
            ffi::ly_ctx_get_module_implemented_ns(self.raw, ns.as_ptr())
        };
        if module.is_null() {
            return None;
        }

        Some(unsafe { SchemaModule::from_raw(self, module) })
    }

    /// Get list of loaded modules.
    ///
    /// Internal modules (loaded during the context creation) can be skipped by
    /// setting "skip_internal" to true.
    pub fn modules(&self, skip_internal: bool) -> SchemaModules<'_> {
        SchemaModules::new(self, skip_internal)
    }

    /// Returns an iterator over all data nodes from all modules in the YANG
    /// context (depth-first search algorithm).
    pub fn traverse(&self) -> impl Iterator<Item = SchemaNode<'_>> {
        self.modules(false).flat_map(|module| module.traverse())
    }

    /// Learn the number of internal modules of the context. Internal modules is
    /// considered one that was loaded during the context creation.
    pub fn internal_module_count(&self) -> u32 {
        unsafe { ffi::ly_ctx_internal_modules_count(self.raw) }
    }

    /// Try to find the model in the searchpaths and load it.
    ///
    /// The context itself is searched for the requested module first. If
    /// revision is not specified (the module of the latest revision is
    /// requested) and there is implemented revision of the requested module
    /// in the context, this implemented revision is returned despite there
    /// might be a newer revision. This behavior is caused by the fact that
    /// it is not possible to have multiple implemented revisions of
    /// the same module in the context.
    ///
    /// If the revision is not specified, the latest revision is loaded.
    ///
    /// The `features` parameter specifies the module features that should be
    /// enabled. If let empty, no features are enabled. The feature string '*'
    /// enables all module features.
    pub fn load_module(
        &mut self,
        name: &str,
        revision: Option<&str>,
        features: &[&str],
    ) -> Result<SchemaModule<'_>> {
        let name = CString::new(name).unwrap();
        let revision_cstr;
        let mut features_ptr;

        // Prepare revision string.
        let revision_ptr = match revision {
            Some(revision) => {
                revision_cstr = CString::new(revision).unwrap();
                revision_cstr.as_ptr()
            }
            None => std::ptr::null(),
        };

        // Prepare features array.
        let features_cstr = features
            .iter()
            .map(|feature| CString::new(*feature).unwrap())
            .collect::<Vec<_>>();
        features_ptr = features_cstr
            .iter()
            .map(|feature| feature.as_ptr())
            .collect::<Vec<_>>();
        features_ptr.push(std::ptr::null());

        let module = unsafe {
            ffi::ly_ctx_load_module(
                self.raw,
                name.as_ptr(),
                revision_ptr,
                features_ptr.as_mut_ptr(),
            )
        };
        if module.is_null() {
            return Err(Error::new(self));
        }

        Ok(unsafe { SchemaModule::from_raw(self, module as *mut _) })
    }

    /// Load several modules at once, each one specified by its name, optional
    /// revision and features (see [`Context::load_module`]).
    ///
    /// Loading a module normally recompiles the schema trees of the whole
    /// context, which is wasteful when several modules are loaded in a row.
    /// This method compiles them only once, after all the modules are loaded.
    ///
    /// The operation is atomic: if any module fails to load, none of them is
    /// added to the context.
    pub fn load_modules(
        &mut self,
        modules: &[(&str, Option<&str>, &[&str])],
    ) -> Result<()> {
        // Defer the compilation of the schema trees.
        let ret = unsafe {
            ffi::ly_ctx_set_options(self.raw, ffi::LY_CTX_EXPLICIT_COMPILE)
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self));
        }

        // Load the modules and compile the schema trees.
        let mut result = Ok(());
        for (name, revision, features) in modules {
            if let Err(error) = self.load_module(name, *revision, features) {
                result = Err(error);
                break;
            }
        }
        if result.is_ok() {
            let ret = unsafe { ffi::ly_ctx_compile(self.raw) };
            if ret != ffi::LY_ERR::LY_SUCCESS {
                result = Err(Error::new(self));
            }
        }

        // Restore the compilation of the schema trees on every context change.
        let ret = unsafe {
            ffi::ly_ctx_unset_options(self.raw, ffi::LY_CTX_EXPLICIT_COMPILE)
        };
        if ret != ffi::LY_ERR::LY_SUCCESS && result.is_ok() {
            result = Err(Error::new(self));
        }

        result
    }

    /// Evaluate an xpath expression on schema nodes.
    pub fn find_xpath(&self, path: &str) -> Result<Set<'_, SchemaNode<'_>>> {
        let path = CString::new(path).unwrap();
        let mut set = std::ptr::null_mut();
        let set_ptr = &mut set;
        let options = 0u32;

        let ret = unsafe {
            ffi::lys_find_xpath(
                self.raw,
                std::ptr::null(),
                path.as_ptr(),
                options,
                set_ptr,
            )
        };
        if ret != ffi::LY_ERR::LY_SUCCESS {
            return Err(Error::new(self));
        }

        let rnodes_count = unsafe { (*set).count } as usize;
        let slice = if rnodes_count == 0 {
            &[]
        } else {
            let rnodes = unsafe { (*set).__bindgen_anon_1.snodes };
            unsafe { slice::from_raw_parts(rnodes, rnodes_count) }
        };

        Ok(Set::new(self, slice))
    }

    /// Get a schema node based on the given data path (JSON format).
    pub fn find_path(&self, path: &str) -> Result<SchemaNode<'_>> {
        let path = CString::new(path).unwrap();

        let rnode = unsafe {
            ffi::lys_find_path(self.raw, std::ptr::null(), path.as_ptr(), 0)
        };
        if rnode.is_null() {
            return Err(Error::new(self));
        }

        Ok(unsafe { SchemaNode::from_raw(self, rnode as *mut _) })
    }
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context").field("raw", &self.raw).finish()
    }
}

impl PartialEq for Context {
    fn eq(&self, other: &Context) -> bool {
        self.raw == other.raw
    }
}

unsafe impl Send for Context {}
unsafe impl Sync for Context {}

impl Drop for Context {
    fn drop(&mut self) {
        unsafe { ffi::ly_ctx_destroy(self.raw) };
    }
}

// ===== impl EmbeddedModuleKey =====

impl EmbeddedModuleKey {
    pub fn new(
        mod_name: &'static str,
        mod_rev: Option<&'static str>,
        submod_name: Option<&'static str>,
        submod_rev: Option<&'static str>,
    ) -> EmbeddedModuleKey {
        EmbeddedModuleKey {
            mod_name,
            mod_rev,
            submod_name,
            submod_rev,
        }
    }

    /// Returns the module name.
    pub fn mod_name(&self) -> &'static str {
        self.mod_name
    }

    /// Returns the module revision.
    pub fn mod_rev(&self) -> Option<&'static str> {
        self.mod_rev
    }

    /// Returns the submodule name.
    pub fn submod_name(&self) -> Option<&'static str> {
        self.submod_name
    }

    /// Returns the submodule revision.
    pub fn submod_rev(&self) -> Option<&'static str> {
        self.submod_rev
    }
}

unsafe impl<'a> Binding<'a> for Context {
    type CType = ffi::ly_ctx;
    type Container = ();

    unsafe fn from_raw(_: &'a Self::Container, raw: *mut Self::CType) -> Self {
        Self {
            raw,
            importer: None,
        }
    }
}

// ===== helper functions =====

fn find_embedded_module<'a>(
    modules: &'a EmbeddedModules,
    mod_name: &'a str,
    mod_rev: Option<&'a str>,
    submod_name: Option<&'a str>,
    submod_rev: Option<&'a str>,
) -> Option<(&'a EmbeddedModuleKey, &'a &'a str)> {
    modules.iter().find(|(key, _)| {
        *key.mod_name == *mod_name
            && (mod_rev.is_none() || key.mod_rev == mod_rev)
            && match submod_name {
                Some(submod_name) => {
                    key.submod_name == Some(submod_name)
                        && (submod_rev.is_none()
                            || key.submod_rev == submod_rev)
                }
                None => key.submod_name.is_none(),
            }
    })
}

unsafe extern "C" fn ly_module_import_cb(
    mod_name: *const c_char,
    mod_rev: *const c_char,
    submod_name: *const c_char,
    submod_rev: *const c_char,
    user_data: *mut c_void,
    format: *mut ffi::LYS_INFORMAT::Type,
    module_data: *mut *const c_char,
    _free_module_data: *mut ffi::ly_module_imp_data_free_clb,
) -> ffi::LY_ERR::Type {
    let modules = &*(user_data as *const EmbeddedModules);
    let mod_name = char_ptr_to_str(mod_name);
    let mod_rev = char_ptr_to_opt_str(mod_rev);
    let submod_name = char_ptr_to_opt_str(submod_name);
    let submod_rev = char_ptr_to_opt_str(submod_rev);

    if let Some((_emod_key, emod_data)) = find_embedded_module(
        modules,
        mod_name,
        mod_rev,
        submod_name,
        submod_rev,
    ) {
        let data = CString::new(*emod_data).unwrap();

        *format = ffi::LYS_INFORMAT::LYS_IN_YANG;
        *module_data = data.as_ptr();
        std::mem::forget(data);
        return ffi::LY_ERR::LY_SUCCESS;
    }

    ffi::LY_ERR::LY_ENOTFOUND
}

// Module import callback calling the closure set with
// `Context::set_module_importer()`.
unsafe extern "C" fn module_importer_cb(
    mod_name: *const c_char,
    mod_rev: *const c_char,
    submod_name: *const c_char,
    submod_rev: *const c_char,
    user_data: *mut c_void,
    format: *mut ffi::LYS_INFORMAT::Type,
    module_data: *mut *const c_char,
    free_module_data: *mut ffi::ly_module_imp_data_free_clb,
) -> ffi::LY_ERR::Type {
    let opt_str = |ptr: *const c_char| -> Option<Option<&str>> {
        if ptr.is_null() {
            return Some(None);
        }
        unsafe { std::ffi::CStr::from_ptr(ptr) }
            .to_str()
            .ok()
            .map(Some)
    };
    let (
        Some(Some(module_name)),
        Some(module_revision),
        Some(submodule_name),
        Some(submodule_revision),
    ) = (
        opt_str(mod_name),
        opt_str(mod_rev),
        opt_str(submod_name),
        opt_str(submod_rev),
    )
    else {
        return ffi::LY_ERR::LY_ENOTFOUND;
    };
    let request = ModuleImportRequest {
        module_name,
        module_revision,
        submodule_name,
        submodule_revision,
    };

    let importer = unsafe { &*(user_data as *const Mutex<ModuleImporter>) };
    let Ok(mut importer) = importer.lock() else {
        return ffi::LY_ERR::LY_ENOTFOUND;
    };
    // Panics must not unwind into libyang.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        importer(&request)
    }));
    let Ok(Some((input_format, data))) = result else {
        return ffi::LY_ERR::LY_ENOTFOUND;
    };
    let Ok(data) = CString::new(data) else {
        return ffi::LY_ERR::LY_ENOTFOUND;
    };
    unsafe {
        *format = input_format as ffi::LYS_INFORMAT::Type;
        *module_data = data.into_raw();
        *free_module_data = Some(free_module_data_cb);
    }
    ffi::LY_ERR::LY_SUCCESS
}

// Frees the module data returned by `module_importer_cb()`.
unsafe extern "C" fn free_module_data_cb(
    module_data: *mut c_void,
    _user_data: *mut c_void,
) {
    drop(unsafe { CString::from_raw(module_data as *mut c_char) });
}
