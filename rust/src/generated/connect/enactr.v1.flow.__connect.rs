///Shorthand for `OwnedView<GetFlowRequestView<'static>>`.
pub type OwnedGetFlowRequestView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::GetFlowRequestView<'static>,
>;
///Shorthand for `OwnedView<GetFlowResponseView<'static>>`.
pub type OwnedGetFlowResponseView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::GetFlowResponseView<'static>,
>;
///Shorthand for `OwnedView<ListFlowsRequestView<'static>>`.
pub type OwnedListFlowsRequestView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::ListFlowsRequestView<'static>,
>;
///Shorthand for `OwnedView<ListFlowsResponseView<'static>>`.
pub type OwnedListFlowsResponseView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::ListFlowsResponseView<'static>,
>;
///Shorthand for `OwnedView<DisableFlowRequestView<'static>>`.
pub type OwnedDisableFlowRequestView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::DisableFlowRequestView<'static>,
>;
///Shorthand for `OwnedView<DisableFlowResponseView<'static>>`.
pub type OwnedDisableFlowResponseView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::DisableFlowResponseView<'static>,
>;
///Shorthand for `OwnedView<EnableFlowRequestView<'static>>`.
pub type OwnedEnableFlowRequestView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::EnableFlowRequestView<'static>,
>;
///Shorthand for `OwnedView<EnableFlowResponseView<'static>>`.
pub type OwnedEnableFlowResponseView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::EnableFlowResponseView<'static>,
>;
///Shorthand for `OwnedView<PutFlowRequestView<'static>>`.
pub type OwnedPutFlowRequestView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::PutFlowRequestView<'static>,
>;
///Shorthand for `OwnedView<PutFlowResponseView<'static>>`.
pub type OwnedPutFlowResponseView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::PutFlowResponseView<'static>,
>;
///Shorthand for `OwnedView<GetFlowSourceRequestView<'static>>`.
pub type OwnedGetFlowSourceRequestView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceRequestView<'static>,
>;
///Shorthand for `OwnedView<GetFlowSourceResponseView<'static>>`.
pub type OwnedGetFlowSourceResponseView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceResponseView<
        'static,
    >,
>;
///Shorthand for `OwnedView<DeleteFlowRequestView<'static>>`.
pub type OwnedDeleteFlowRequestView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowRequestView<'static>,
>;
///Shorthand for `OwnedView<DeleteFlowResponseView<'static>>`.
pub type OwnedDeleteFlowResponseView = ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowResponseView<'static>,
>;
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::GetFlowResponse>
for crate::generated::proto::enactr::v1::__buffa::view::GetFlowResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::GetFlowResponse>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::GetFlowResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::ListFlowsResponse>
for crate::generated::proto::enactr::v1::__buffa::view::ListFlowsResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::ListFlowsResponse>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::ListFlowsResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::DisableFlowResponse>
for crate::generated::proto::enactr::v1::__buffa::view::DisableFlowResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::DisableFlowResponse>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::DisableFlowResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::EnableFlowResponse>
for crate::generated::proto::enactr::v1::__buffa::view::EnableFlowResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::EnableFlowResponse>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::EnableFlowResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::PutFlowResponse>
for crate::generated::proto::enactr::v1::__buffa::view::PutFlowResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::PutFlowResponse>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::PutFlowResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::GetFlowSourceResponse>
for crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::GetFlowSourceResponse>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceResponseView<
        'static,
    >,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::DeleteFlowResponse>
for crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::DeleteFlowResponse>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::Flow>
for crate::generated::proto::enactr::v1::__buffa::view::FlowView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::Flow>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::FlowView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::PutFlowRequest>
for crate::generated::proto::enactr::v1::__buffa::view::PutFlowRequestView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::PutFlowRequest>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::PutFlowRequestView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::GetFlowSourceRequest>
for crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceRequestView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::GetFlowSourceRequest>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceRequestView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::DeleteFlowRequest>
for crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowRequestView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::DeleteFlowRequest>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowRequestView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::DisableFlowRequest>
for crate::generated::proto::enactr::v1::__buffa::view::DisableFlowRequestView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::DisableFlowRequest>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::DisableFlowRequestView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::EnableFlowRequest>
for crate::generated::proto::enactr::v1::__buffa::view::EnableFlowRequestView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::EnableFlowRequest>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::EnableFlowRequestView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::GetFlowRequest>
for crate::generated::proto::enactr::v1::__buffa::view::GetFlowRequestView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::GetFlowRequest>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::GetFlowRequestView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::ListFlowsRequest>
for crate::generated::proto::enactr::v1::__buffa::view::ListFlowsRequestView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::generated::proto::enactr::v1::ListFlowsRequest>
for ::buffa::view::OwnedView<
    crate::generated::proto::enactr::v1::__buffa::view::ListFlowsRequestView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
/// Full service name for this service.
pub const FLOW_SERVICE_SERVICE_NAME: &str = "enactr.v1.FlowService";
/// Static [`Spec`](::connectrpc::Spec) for the `GetFlow` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const FLOW_SERVICE_GET_FLOW_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/enactr.v1.FlowService/GetFlow",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `ListFlows` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const FLOW_SERVICE_LIST_FLOWS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/enactr.v1.FlowService/ListFlows",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `DisableFlow` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const FLOW_SERVICE_DISABLE_FLOW_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/enactr.v1.FlowService/DisableFlow",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `EnableFlow` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const FLOW_SERVICE_ENABLE_FLOW_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/enactr.v1.FlowService/EnableFlow",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `PutFlow` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const FLOW_SERVICE_PUT_FLOW_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/enactr.v1.FlowService/PutFlow",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `GetFlowSource` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const FLOW_SERVICE_GET_FLOW_SOURCE_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/enactr.v1.FlowService/GetFlowSource",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `DeleteFlow` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const FLOW_SERVICE_DELETE_FLOW_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/enactr.v1.FlowService/DeleteFlow",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Server trait for FlowService.
///
/// # Implementing handlers
///
/// Implement methods with plain `async fn`; the returned future satisfies
/// the `Send` bound automatically.
///
/// **Unary and server-streaming requests** arrive as
/// [`ServiceRequest<'_, Req>`](::connectrpc::ServiceRequest): a zero-copy
/// view of the request plus its body, valid for the duration of the call.
/// Fields are read directly (`request.name` is a `&str` into the decoded
/// buffer) and the borrow may be held across `.await` points. Anything
/// that must outlive the call — `tokio::spawn`, channels, server state,
/// or data captured by a returned response stream — takes owned data:
/// call `request.to_owned_message()` (or copy the specific fields)
/// first.
///
/// **Client-streaming and bidi requests** arrive as
/// [`InboundStream<Req>`](::connectrpc::InboundStream) — a
/// `ServiceStream` of [`StreamMessage`](::connectrpc::StreamMessage)s.
/// Each item owns its decoded buffer and is `Send + 'static`, so items
/// can be buffered or moved into spawned tasks; read fields zero-copy
/// through the generated accessor methods (`item.name()`) or `.view()`,
/// convert with `.to_owned_message()`, or yield an item back unchanged —
/// `StreamMessage<M>` implements `Encodable<M>`.
///
/// Request types resolved through `extern_path` (e.g. well-known types
/// from another crate) use the same wrappers; the crate that owns the
/// type must be generated with buffa ≥ 0.9.0 and views enabled so the
/// backing `HasMessageView` impl exists.
///
/// The `impl Encodable<Out>` return bound accepts the owned `Out`, the
/// generated `OutView<'_>` / `OwnedOutView`,
/// [`MaybeBorrowed`](::connectrpc::MaybeBorrowed), or
/// [`PreEncoded`](::connectrpc::PreEncoded) for handlers that encode a
/// non-`'static` view internally and pass the bytes across the handler
/// boundary. View bodies are not emitted for output types mapped via
/// `extern_path` (the impl would be an orphan); return owned for
/// WKT/extern outputs.
///
/// Server-streaming and bidi-streaming methods return
/// `ServiceStream<impl Encodable<Out> + Send + use<Self>>`. The
/// `use<Self>` precise-capturing clause excludes `&self`'s lifetime and
/// the request's lifetime (unary methods use `use<'a, Self>` and may
/// borrow from `&self`), so stream items must be `'static` and cannot
/// borrow from the request. To stream view-encoded data, encode each
/// item inside the stream body and yield
/// [`PreEncoded`](::connectrpc::PreEncoded) — see its `# Streaming
/// example` doc.
#[allow(clippy::type_complexity)]
pub trait FlowService: Send + Sync + 'static {
    /// Handle the GetFlow RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn get_flow<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::generated::proto::enactr::v1::GetFlowRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::generated::proto::enactr::v1::GetFlowResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// Handle the ListFlows RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn list_flows<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::generated::proto::enactr::v1::ListFlowsRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::generated::proto::enactr::v1::ListFlowsResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// A definition is disabled without touching its file: the row stops
    /// matching events and stops accepting dispatches, and the repository keeps
    /// authoring what it authored.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn disable_flow<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::generated::proto::enactr::v1::DisableFlowRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::generated::proto::enactr::v1::DisableFlowResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// Handle the EnableFlow RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn enable_flow<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::generated::proto::enactr::v1::EnableFlowRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::generated::proto::enactr::v1::EnableFlowResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// Authoring RPCs for flows stored directly in Enactr (`enactr://<path>`).
    /// Git-backed flows are authored in their repository and rejected here.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn put_flow<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::generated::proto::enactr::v1::PutFlowRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::generated::proto::enactr::v1::PutFlowResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// Handle the GetFlowSource RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn get_flow_source<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::generated::proto::enactr::v1::GetFlowSourceRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::generated::proto::enactr::v1::GetFlowSourceResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
    /// Handle the DeleteFlow RPC.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn delete_flow<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::generated::proto::enactr::v1::DeleteFlowRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::generated::proto::enactr::v1::DeleteFlowResponse,
            > + Send + use<'a, Self>,
        >,
    > + Send;
}
/// Extension trait for registering a service implementation with a Router.
///
/// This trait is automatically implemented for all types that implement the service trait.
/// Prefer [`Router::add_service`](::connectrpc::Router::add_service) for
/// top-down registration; `register` remains available for compatibility
/// and cases where the service-first call shape is more convenient.
///
/// # Example
///
/// ```rust,ignore
/// use std::sync::Arc;
///
/// let service = Arc::new(MyServiceImpl);
/// let router = service.register(Router::new());
/// ```
pub trait FlowServiceExt: FlowService {
    /// Register this service implementation with a Router.
    ///
    /// Takes ownership of the `Arc<Self>` and returns a new Router with
    /// this service's methods registered.
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router;
}
impl<S: FlowService> FlowServiceExt for S {
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router {
        router
            .route_view(
                FLOW_SERVICE_SERVICE_NAME,
                "GetFlow",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::generated::proto::enactr::v1::__buffa::view::GetFlowRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::generated::proto::enactr::v1::GetFlowRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.get_flow(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::generated::proto::enactr::v1::GetFlowResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(FLOW_SERVICE_GET_FLOW_SPEC)
            .route_view(
                FLOW_SERVICE_SERVICE_NAME,
                "ListFlows",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::generated::proto::enactr::v1::__buffa::view::ListFlowsRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::generated::proto::enactr::v1::ListFlowsRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.list_flows(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::generated::proto::enactr::v1::ListFlowsResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(FLOW_SERVICE_LIST_FLOWS_SPEC)
            .route_view(
                FLOW_SERVICE_SERVICE_NAME,
                "DisableFlow",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::generated::proto::enactr::v1::__buffa::view::DisableFlowRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::generated::proto::enactr::v1::DisableFlowRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.disable_flow(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::generated::proto::enactr::v1::DisableFlowResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(FLOW_SERVICE_DISABLE_FLOW_SPEC)
            .route_view(
                FLOW_SERVICE_SERVICE_NAME,
                "EnableFlow",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::generated::proto::enactr::v1::__buffa::view::EnableFlowRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::generated::proto::enactr::v1::EnableFlowRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.enable_flow(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::generated::proto::enactr::v1::EnableFlowResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(FLOW_SERVICE_ENABLE_FLOW_SPEC)
            .route_view(
                FLOW_SERVICE_SERVICE_NAME,
                "PutFlow",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::generated::proto::enactr::v1::__buffa::view::PutFlowRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::generated::proto::enactr::v1::PutFlowRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.put_flow(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::generated::proto::enactr::v1::PutFlowResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(FLOW_SERVICE_PUT_FLOW_SPEC)
            .route_view(
                FLOW_SERVICE_SERVICE_NAME,
                "GetFlowSource",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::generated::proto::enactr::v1::GetFlowSourceRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.get_flow_source(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::generated::proto::enactr::v1::GetFlowSourceResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(FLOW_SERVICE_GET_FLOW_SOURCE_SPEC)
            .route_view(
                FLOW_SERVICE_SERVICE_NAME,
                "DeleteFlow",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::generated::proto::enactr::v1::DeleteFlowRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.delete_flow(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::generated::proto::enactr::v1::DeleteFlowResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(FLOW_SERVICE_DELETE_FLOW_SPEC)
    }
}
/// Type-inference marker used by [`Router::add_service`](::connectrpc::Router::add_service).
#[doc(hidden)]
pub struct FlowServiceRegisterMarker;
impl<S: FlowService> ::connectrpc::ServiceRegister<FlowServiceRegisterMarker>
for ::std::sync::Arc<S> {
    fn register_service(self, router: ::connectrpc::Router) -> ::connectrpc::Router {
        <S as FlowServiceExt>::register(self, router)
    }
}
/// Monomorphic dispatcher for `FlowService`.
///
/// Unlike `.register(Router)` which type-erases each method into an `Arc<dyn ErasedHandler>` stored in a `HashMap`, this struct dispatches via a compile-time `match` on method name: no vtable, no hash lookup.
///
/// # Example
///
/// ```rust,ignore
/// use connectrpc::ConnectRpcService;
///
/// let server = FlowServiceServer::new(MyImpl);
/// let service = ConnectRpcService::new(server);
/// // hand `service` to axum/hyper as a fallback_service
/// ```
pub struct FlowServiceServer<T> {
    inner: ::std::sync::Arc<T>,
}
impl<T: FlowService> FlowServiceServer<T> {
    /// Wrap a service implementation in a monomorphic dispatcher.
    pub fn new(service: T) -> Self {
        Self {
            inner: ::std::sync::Arc::new(service),
        }
    }
    /// Wrap an already-`Arc`'d service implementation.
    pub fn from_arc(inner: ::std::sync::Arc<T>) -> Self {
        Self { inner }
    }
}
impl<T> Clone for FlowServiceServer<T> {
    fn clone(&self) -> Self {
        Self {
            inner: ::std::sync::Arc::clone(&self.inner),
        }
    }
}
impl<T: FlowService> ::connectrpc::Dispatcher for FlowServiceServer<T> {
    #[inline]
    fn lookup(
        &self,
        path: &str,
    ) -> Option<::connectrpc::dispatcher::codegen::MethodDescriptor> {
        let method = path.strip_prefix("enactr.v1.FlowService/")?;
        match method {
            "GetFlow" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(FLOW_SERVICE_GET_FLOW_SPEC),
                )
            }
            "ListFlows" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(FLOW_SERVICE_LIST_FLOWS_SPEC),
                )
            }
            "DisableFlow" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(FLOW_SERVICE_DISABLE_FLOW_SPEC),
                )
            }
            "EnableFlow" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(FLOW_SERVICE_ENABLE_FLOW_SPEC),
                )
            }
            "PutFlow" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(FLOW_SERVICE_PUT_FLOW_SPEC),
                )
            }
            "GetFlowSource" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(FLOW_SERVICE_GET_FLOW_SOURCE_SPEC),
                )
            }
            "DeleteFlow" => {
                Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(FLOW_SERVICE_DELETE_FLOW_SPEC),
                )
            }
            _ => None,
        }
    }
    fn call_unary(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::Payload,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::UnaryResult {
        let Some(method) = path.strip_prefix("enactr.v1.FlowService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_unary(path);
        };
        let _ = (&ctx, &request, &format);
        match method {
            "GetFlow" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::generated::proto::enactr::v1::GetFlowRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::generated::proto::enactr::v1::__buffa::view::GetFlowRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::generated::proto::enactr::v1::GetFlowRequest,
                    >::from_parts(&req, &body);
                    svc.get_flow(ctx, req)
                        .await?
                        .encode::<
                            crate::generated::proto::enactr::v1::GetFlowResponse,
                        >(format)
                })
            }
            "ListFlows" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::generated::proto::enactr::v1::ListFlowsRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::generated::proto::enactr::v1::__buffa::view::ListFlowsRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::generated::proto::enactr::v1::ListFlowsRequest,
                    >::from_parts(&req, &body);
                    svc.list_flows(ctx, req)
                        .await?
                        .encode::<
                            crate::generated::proto::enactr::v1::ListFlowsResponse,
                        >(format)
                })
            }
            "DisableFlow" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::generated::proto::enactr::v1::DisableFlowRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::generated::proto::enactr::v1::__buffa::view::DisableFlowRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::generated::proto::enactr::v1::DisableFlowRequest,
                    >::from_parts(&req, &body);
                    svc.disable_flow(ctx, req)
                        .await?
                        .encode::<
                            crate::generated::proto::enactr::v1::DisableFlowResponse,
                        >(format)
                })
            }
            "EnableFlow" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::generated::proto::enactr::v1::EnableFlowRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::generated::proto::enactr::v1::__buffa::view::EnableFlowRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::generated::proto::enactr::v1::EnableFlowRequest,
                    >::from_parts(&req, &body);
                    svc.enable_flow(ctx, req)
                        .await?
                        .encode::<
                            crate::generated::proto::enactr::v1::EnableFlowResponse,
                        >(format)
                })
            }
            "PutFlow" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::generated::proto::enactr::v1::PutFlowRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::generated::proto::enactr::v1::__buffa::view::PutFlowRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::generated::proto::enactr::v1::PutFlowRequest,
                    >::from_parts(&req, &body);
                    svc.put_flow(ctx, req)
                        .await?
                        .encode::<
                            crate::generated::proto::enactr::v1::PutFlowResponse,
                        >(format)
                })
            }
            "GetFlowSource" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::generated::proto::enactr::v1::GetFlowSourceRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::generated::proto::enactr::v1::GetFlowSourceRequest,
                    >::from_parts(&req, &body);
                    svc.get_flow_source(ctx, req)
                        .await?
                        .encode::<
                            crate::generated::proto::enactr::v1::GetFlowSourceResponse,
                        >(format)
                })
            }
            "DeleteFlow" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::generated::proto::enactr::v1::DeleteFlowRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::generated::proto::enactr::v1::DeleteFlowRequest,
                    >::from_parts(&req, &body);
                    svc.delete_flow(ctx, req)
                        .await?
                        .encode::<
                            crate::generated::proto::enactr::v1::DeleteFlowResponse,
                        >(format)
                })
            }
            _ => ::connectrpc::dispatcher::codegen::unimplemented_unary(path),
        }
    }
    fn call_server_streaming(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        request: ::buffa::bytes::Bytes,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::StreamingResult {
        let Some(method) = path.strip_prefix("enactr.v1.FlowService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_streaming(path);
        };
        let _ = (&ctx, &request, &format);
        match method {
            _ => ::connectrpc::dispatcher::codegen::unimplemented_streaming(path),
        }
    }
    fn call_client_streaming(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        requests: ::connectrpc::dispatcher::codegen::RequestStream,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::UnaryResult {
        let Some(method) = path.strip_prefix("enactr.v1.FlowService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_unary(path);
        };
        let _ = (&ctx, &requests, &format);
        match method {
            _ => ::connectrpc::dispatcher::codegen::unimplemented_unary(path),
        }
    }
    fn call_bidi_streaming(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        requests: ::connectrpc::dispatcher::codegen::RequestStream,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::StreamingResult {
        let Some(method) = path.strip_prefix("enactr.v1.FlowService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_streaming(path);
        };
        let _ = (&ctx, &requests, &format);
        match method {
            _ => ::connectrpc::dispatcher::codegen::unimplemented_streaming(path),
        }
    }
}
/// Client for this service.
///
/// Generic over `T: ClientTransport`. For **gRPC** (HTTP/2), use
/// `Http2Connection` — it has honest `poll_ready` and composes with
/// `tower::balance` for multi-connection load balancing. For **Connect
/// over HTTP/1.1** (or unknown protocol), use `HttpClient`.
///
/// # Example (gRPC / HTTP/2)
///
/// ```rust,ignore
/// use connectrpc::client::{Http2Connection, ClientConfig};
/// use connectrpc::Protocol;
///
/// let uri: http::Uri = "http://localhost:8080".parse()?;
/// let conn = Http2Connection::connect_plaintext(uri.clone()).await?.shared(1024);
/// let config = ClientConfig::new(uri).with_protocol(Protocol::Grpc);
///
/// let client = FlowServiceClient::new(conn, config);
/// let response = client.get_flow(request).await?;
/// ```
///
/// # Example (Connect / HTTP/1.1 or ALPN)
///
/// ```rust,ignore
/// use connectrpc::client::{HttpClient, ClientConfig};
///
/// let http = HttpClient::plaintext();  // cleartext http:// only
/// let config = ClientConfig::new("http://localhost:8080".parse()?);
///
/// let client = FlowServiceClient::new(http, config);
/// let response = client.get_flow(request).await?;
/// ```
///
/// # Working with the response
///
/// Unary calls return [`UnaryResponse<OwnedView<FooView>>`](::connectrpc::client::UnaryResponse).
/// [`view()`](::connectrpc::client::UnaryResponse::view) borrows the response
/// message, so field access is zero-copy:
///
/// ```rust,ignore
/// let resp = client.get_flow(request).await?;
/// let name: &str = resp.view().name;  // borrow into the response buffer
/// ```
///
/// If you need the owned struct (e.g. to store or pass by value), use
/// [`into_owned()`](::connectrpc::client::UnaryResponse::into_owned):
///
/// ```rust,ignore
/// let owned = client.get_flow(request).await?.into_owned();
/// ```
///
/// [`into_view()`](::connectrpc::client::UnaryResponse::into_view) keeps the
/// zero-copy decoded body (an `OwnedView`) without copying; field access on it
/// goes through `.reborrow()`. Streaming responses yield one
/// [`StreamMessage`](::connectrpc::StreamMessage) per received message from
/// `.message().await` — read fields zero-copy through the generated accessor
/// methods (`msg.name()`) or `.view()`, or convert with `.to_owned_message()`.
#[derive(Clone)]
pub struct FlowServiceClient<T> {
    transport: T,
    config: ::connectrpc::client::ClientConfig,
}
impl<T> FlowServiceClient<T>
where
    T: ::connectrpc::client::ClientTransport,
    <T::ResponseBody as ::connectrpc::http_body::Body>::Error: ::std::fmt::Display,
{
    /// Create a new client with the given transport and configuration.
    pub fn new(transport: T, config: ::connectrpc::client::ClientConfig) -> Self {
        Self { transport, config }
    }
    /// Get the client configuration.
    pub fn config(&self) -> &::connectrpc::client::ClientConfig {
        &self.config
    }
    /// Get a mutable reference to the client configuration.
    pub fn config_mut(&mut self) -> &mut ::connectrpc::client::ClientConfig {
        &mut self.config
    }
    /// Call the GetFlow RPC. Sends a request to /enactr.v1.FlowService/GetFlow.
    pub async fn get_flow(
        &self,
        request: crate::generated::proto::enactr::v1::GetFlowRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::GetFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.get_flow_with_options(request, ::connectrpc::client::CallOptions::default())
            .await
    }
    /// Call the GetFlow RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn get_flow_with_options(
        &self,
        request: crate::generated::proto::enactr::v1::GetFlowRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::GetFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                FLOW_SERVICE_GET_FLOW_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the ListFlows RPC. Sends a request to /enactr.v1.FlowService/ListFlows.
    pub async fn list_flows(
        &self,
        request: crate::generated::proto::enactr::v1::ListFlowsRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::ListFlowsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.list_flows_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the ListFlows RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn list_flows_with_options(
        &self,
        request: crate::generated::proto::enactr::v1::ListFlowsRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::ListFlowsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                FLOW_SERVICE_LIST_FLOWS_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the DisableFlow RPC. Sends a request to /enactr.v1.FlowService/DisableFlow.
    pub async fn disable_flow(
        &self,
        request: crate::generated::proto::enactr::v1::DisableFlowRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::DisableFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.disable_flow_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the DisableFlow RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn disable_flow_with_options(
        &self,
        request: crate::generated::proto::enactr::v1::DisableFlowRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::DisableFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                FLOW_SERVICE_DISABLE_FLOW_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the EnableFlow RPC. Sends a request to /enactr.v1.FlowService/EnableFlow.
    pub async fn enable_flow(
        &self,
        request: crate::generated::proto::enactr::v1::EnableFlowRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::EnableFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.enable_flow_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the EnableFlow RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn enable_flow_with_options(
        &self,
        request: crate::generated::proto::enactr::v1::EnableFlowRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::EnableFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                FLOW_SERVICE_ENABLE_FLOW_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the PutFlow RPC. Sends a request to /enactr.v1.FlowService/PutFlow.
    pub async fn put_flow(
        &self,
        request: crate::generated::proto::enactr::v1::PutFlowRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::PutFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.put_flow_with_options(request, ::connectrpc::client::CallOptions::default())
            .await
    }
    /// Call the PutFlow RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn put_flow_with_options(
        &self,
        request: crate::generated::proto::enactr::v1::PutFlowRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::PutFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                FLOW_SERVICE_PUT_FLOW_SPEC.with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the GetFlowSource RPC. Sends a request to /enactr.v1.FlowService/GetFlowSource.
    pub async fn get_flow_source(
        &self,
        request: crate::generated::proto::enactr::v1::GetFlowSourceRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.get_flow_source_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the GetFlowSource RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn get_flow_source_with_options(
        &self,
        request: crate::generated::proto::enactr::v1::GetFlowSourceRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::GetFlowSourceResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                FLOW_SERVICE_GET_FLOW_SOURCE_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the DeleteFlow RPC. Sends a request to /enactr.v1.FlowService/DeleteFlow.
    pub async fn delete_flow(
        &self,
        request: crate::generated::proto::enactr::v1::DeleteFlowRequest,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.delete_flow_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the DeleteFlow RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn delete_flow_with_options(
        &self,
        request: crate::generated::proto::enactr::v1::DeleteFlowRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::generated::proto::enactr::v1::__buffa::view::DeleteFlowResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                FLOW_SERVICE_DELETE_FLOW_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
}
